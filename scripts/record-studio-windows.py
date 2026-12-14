"""Route real keys and pointer clicks to the front window of the Writing Desk."""
from pathlib import Path
import sys

ports = Path(__file__).resolve().parents[1] / "ports"
sys.path.insert(0, str(ports / "windows"))
from desktop import desktop

special = {"home": 0x24, "end": 0x23, "enter": 0x0D, "escape": 0x1B}
with desktop(Path(sys.argv[1]), Path(sys.argv[2])) as (capture, key, click, _, _):
    for line in (ports / "studio.steps").read_text().splitlines():
        step, title, count, action = line.split(":")
        if "," in action:
            click(window, *map(int, action.split(",")))
        elif action:
            *mods, name = action.split("-")
            key(window, special[name] if name in special else ord(name.upper()),
                ctrl="ctrl" in mods, shift="shift" in mods)
        witness = [] if title in ("Review drafts", "Clear reviews") else [((8, 64), (242, 244, 245))]
        window = capture(step, title, int(count), witness_pixels=witness)
