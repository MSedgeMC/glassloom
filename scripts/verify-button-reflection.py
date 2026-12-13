"""Register desktop captures and build the magnified button comparison."""
import argparse
import json
from pathlib import Path
import runpy

import numpy as np
from PIL import Image

from button_optics import LAST, SCROLL, recording, verify
from button_scroll_metrics import reference

ROOT = SCROLL / "reflection"


def triplets(theme, scene):
    stripes = scene == "stripes"
    study = SCROLL / ("paired/stripes" if stripes else "exposure/photos") / theme
    run = "60" if stripes else "wheel" if scene == "camera" else "brick"
    samples = []
    expected = reference(scene)
    # Choose the same one-point steps in both appearances. For the photographs,
    # take the first presentation at each position, including the return leg
    # only when the outgoing stream missed the position.
    for app in ("gpui", "swiftui"):
        indexes, frames = recording(study / app / run, expected, stripes)
        first = {int(offset): frame for offset, frame in zip(indexes[::-1], frames[::-1], strict=True)}
        samples.append(np.stack([first[i] for i in range(1, 33)]))
    with Image.open(ROOT / "warp" / theme / (scene + ".png")) as im:
        grid = np.asarray(im.convert("RGB")).reshape(-1, 80, 10, 224, 3)
    samples.append(grid.transpose(0, 2, 1, 3, 4).reshape(-1, 80, 224, 3)[1:33])
    return np.concatenate(samples, axis=2).reshape(32 * 80, 3 * 224, 3)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write-strips", action="store_true", help="Regenerate the lossless showcase strips")
    args = parser.parse_args()
    verify(ROOT / "warp", check_recorded=True)
    linux = runpy.run_path(str(Path(__file__).with_name("verify-linux-scroll.py")))["verify"]
    for theme in ("light", "dark"):
        folder = ROOT / "linux" / theme
        assert linux(folder, theme) == json.loads((folder / "results.json").read_text())
        for scene in LAST:
            pixels = triplets(theme, scene)
            path = ROOT / f"{theme}-{scene}.webp"
            if args.write_strips:
                Image.fromarray(pixels).save(path, lossless=True)
            with Image.open(path) as im:
                np.testing.assert_array_equal(np.asarray(im), pixels, err_msg=str(path))
    print("Verified the WARP motion measurements, Linux replays and 192 matched button triplets")


if __name__ == "__main__":
    main()
