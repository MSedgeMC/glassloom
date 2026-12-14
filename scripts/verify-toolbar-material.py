"""Check that one control adjusts search, inline commands and More on a fixed backdrop."""
import argparse
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[1] / "evidence/interaction/adaptive-toolbar/search/material"


def compare(folder, scale):
    def frame(name, width=520):
        with Image.open(folder / f"{name}.png") as image:
            assert abs(image.width - width*scale) <= 2, (folder, name, image.size)
            return np.asarray(image.convert("RGB"), dtype=np.int16)

    def sample(image, left, right, top=52, bottom=74):
        return image[round(top*scale):round(bottom*scale), round(left*scale):round(right*scale)]

    def response(a, b, left, right):
        # The exposed stripes above the lenses must stay still.
        assert np.array_equal(sample(a, left, right, 6, 25), sample(b, left, right, 6, 25))
        delta = abs(sample(a, left, right) - sample(b, left, right)).mean()
        assert delta > 8, (folder, left, right, delta)
        return round(float(delta), 1)

    # Swatches reflect the active palette independently of the toolbar.
    # Search, inline Next and the overflow submenu each choose a new one.
    for name, color in (("start", 0x218a99), ("sunrise", 0xff955f), ("inline", 0x4764a7),
                        ("overflow", 0x729356)):
        image = frame(name, 300 if name == "overflow" else 520)
        rgb = (color >> 16, color >> 8 & 255, color & 255)
        assert np.all(sample(image, 34, 58, 208, 220) == rgb), (folder, name)

    clear, frost, opaque = (frame(name) for name in ("clear", "frosted", "opaque"))
    field = response(clear, frost, 100, 370)
    buttons = response(clear, frost, 438, 506)
    # Compare an empty stretch of the editor with the common capsule face.
    face = sample(opaque, 100, 370)
    assert np.all(face == face[0, 0]), folder
    assert (sample(opaque, 438, 506) == face[0, 0]).all(axis=2).mean() > .75, folder
    narrow, strong = (frame("compact-" + name, 300) for name in ("clear", "frosted"))
    compact = response(narrow, strong, 50, 220)
    more = response(narrow, strong, 260, 286)
    print(f"X11 {scale}× mean channel change · search {field}, group {buttons}, compact {compact}, More {more}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, nargs="?", default=ROOT)
    args = parser.parse_args()
    for scale in (1, 1.25, 1.5, 2):
        compare(args.root / str(scale), scale)
