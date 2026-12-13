"""Register desktop captures and build the magnified button comparison."""
import argparse
import json
from pathlib import Path
import runpy

import numpy as np
from PIL import Image

from button_optics import LAST, SCROLL, recording, verify
from button_scroll_metrics import reference
from toolbar_motion import verify_toolbar

ROOT = SCROLL / "reflection"
METAL = Path(__file__).resolve().parents[1] / "evidence/macos/metal-motion"


def verify_region_repeat():
    # The shadow deltas must come from the same shader as the base frames.
    def read(name):
        return json.loads((METAL / name).read_text())

    assert read("environment.json")["shader_sha256"] == read("repeat-environment.json")["shader_sha256"]
    first, repeat = read("regions.json"), read("repeat-regions.json")
    assert first.keys() == repeat.keys()
    for key, original in first.items():
        other = repeat[key]
        for field in ("lenses", "full_pixels", "copied_pixels"):
            assert original[field] == other[field], (key, field)
        for row in (original, other):
            assert 0 < row["copied_pixels"] <= row["full_pixels"], key
            if row["copied_pixels"] == row["full_pixels"]:
                assert row["max_error"] == 0, key
            assert row["max_error"] <= 4 and row["mean_error"] < .1, key


def comparison(theme, scene):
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
    for renderer in (METAL, ROOT / "warp"):
        with Image.open(renderer / theme / (scene + ".png")) as im:
            grid = np.asarray(im.convert("RGB")).reshape(-1, 80, 10, 224, 3)
        samples.append(grid.transpose(0, 2, 1, 3, 4).reshape(-1, 80, 224, 3)[1:33])
    return np.concatenate(samples, axis=2).reshape(32 * 80, 4 * 224, 3)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write-strips", action="store_true", help="Regenerate the lossless showcase strips")
    args = parser.parse_args()
    verify(METAL, check_recorded=True)
    verify_region_repeat()
    verify_toolbar(METAL, check_recorded=True, with_shadow=True)
    verify(ROOT / "warp", check_recorded=True)
    linux = runpy.run_path(str(Path(__file__).with_name("verify-linux-scroll.py")))["verify"]
    for theme in ("light", "dark"):
        folder = ROOT / "linux" / theme
        assert linux(folder, theme) == json.loads((folder / "results.json").read_text())
        for scene in LAST:
            pixels = comparison(theme, scene)
            path = ROOT / f"{theme}-{scene}.webp"
            if args.write_strips:
                Image.fromarray(pixels).save(path, lossless=True)
            with Image.open(path) as im:
                np.testing.assert_array_equal(np.asarray(im), pixels, err_msg=str(path))
    print("Verified Metal region repeat, shadows, Metal and WARP motion, Linux replays and 192 matched four-way comparisons")


if __name__ == "__main__":
    main()
