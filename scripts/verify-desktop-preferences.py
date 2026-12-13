#!/usr/bin/env python3
"""Grade Linux desktop changes against native references, host events and AT-SPI."""
import argparse
from functools import lru_cache
from hashlib import sha256
from itertools import groupby, product
import json
from pathlib import Path
import re

import numpy as np
from PIL import Image

from fixture import capsule_masks, center_y, read_rgb

MAC = Path(__file__).resolve().parents[1]/"evidence/macos/contrast"
PRESETS = ("clear", "regular", "frosted")
MATERIAL = (*PRESETS, "edited-high", "edited", "standard", "restored")
DRAG = ("held", "contrast", "edited-high", "edited", "again", "still", "reverse", "returned",
        "resumed", "edited-restored", "restored", "released")
# Exclude text outside the lens, including the slider's per-paint trace tag.
CROPS = {"material": (226, 110, 474, 190), "switch": (144, 76, 216, 124),
         "slider": (96, 68, 272, 116)}


def collect(folder, scale, study, names):
    box = tuple(x * scale for x in CROPS[study])
    frames = []
    for name in names:
        with Image.open(folder/f"{name}.png") as image:
            size = (700, 364) if study == "material" else (360, 200)
            assert image.size == tuple(x * scale for x in size), (folder, name, image.size)
            frames.append(np.asarray(image.crop(box).convert("RGB")))
    strip = np.vstack(frames)
    log = (folder/"window.log").read_text()
    if study == "material":
        return strip, dict(renders=re.findall(r"^desktop contrast=(\w+) dark=(\w+)$", log, re.M))
    changes = (re.findall(r"^switch change (.+)$", log, re.M) if study == "switch" else
               re.findall(r"^slider-trace \d+ value \d+ (.+)$", log, re.M))
    return strip, dict(changes=changes, states=json.loads((folder/"preferences.json").read_text()))


@lru_cache(None)
def references(theme, scale):
    # Register at native resolution, then area-average the 2× specimen for 1×.
    bare = read_rgb(MAC/"increased"/theme, "steps-backdrop")
    targets = {}
    for renderer, source, name in (("metal", "metal", "gpui"), ("swiftui", "increased", "swiftui")):
        targets[renderer] = {}
        for style in PRESETS:
            frame = read_rgb(MAC/source/theme, f"steps-{name}-{style}")
            cy = round(center_y(bare, frame))
            crop = Image.fromarray(frame[cy-80:cy+80, 452:948].astype(np.uint8))
            resized = crop.resize((248*scale, 80*scale), Image.Resampling.BOX)
            targets[renderer][style] = np.array(resized, dtype=np.int16)
    _, masks = capsule_masks(np.empty((80*scale, 700*scale)), 40*scale)
    return targets, {k: v[:, 226*scale:474*scale] for k, v in masks.items()}


def material(frames, row, theme, scale):
    dark = str(theme == "dark").lower()
    assert [tuple(k) for k, _ in groupby(row["renders"])] == [
        ("true", dark), ("false", dark), ("true", dark)], row
    targets, masks = references(theme, scale)
    scores = {}
    for renderer, presets in targets.items():
        scores[renderer] = {}
        for name, native in presets.items():
            error = abs(frames[name] - native)
            scores[renderer][name] = {k: round(float(error[mask].mean()), 3) for k, mask in masks.items()}
            if renderer == "metal":
                assert max(scores[renderer][name].values()) < 4, (theme, scale, name, scores)
    return scores


def grade(study, frames, row, theme, scale):
    def same(a, *others):
        for b in others:
            np.testing.assert_array_equal(frames[a], frames[b], err_msg=f"{study} {a} vs {b}")

    def different(a, b):
        # On the slider grade the thumb itself, independently of the strength preview.
        error = abs(frames[a] - frames[b])
        if study == "slider":
            error = error[:, 124*scale:169*scale]
        assert error.mean() > 2, (study, a, b, error.mean())

    if study == "material":
        same("regular", "edited-high", "restored")
        different("standard", "edited")
        different("standard", "regular")
        return material(frames, row, theme, scale)

    switch = study == "switch"
    assert row["changes"] == (["true"] if switch else ["75", "30", "75"]), row
    assert [s["frame"] for s in row["states"]] == list(DRAG), row
    for state in row["states"]:
        if switch:
            assert state["value"] is (state["frame"] == "released"), state
        else:
            expected = 30 if state["frame"] == "reverse" else 75
            assert state["value"] == expected and state["focused"], state
    same("contrast", "edited-high", "again", "resumed")
    same("held", "restored")
    same("edited", "edited-restored")
    same("still", "returned")
    different("held", "edited")
    different("held", "contrast")
    different("still", "reverse")
    different("held", "released")
    # The reduced switch drops its lens. The slider keeps its static held shape.
    (different if switch else same)("contrast", "still")


def verify(source, output, recorded):
    if not recorded:
        output.mkdir(parents=True, exist_ok=True)
    index = output/"results.json"
    rows = json.loads(index.read_text()) if recorded else {}
    maxima = {"metal": 0., "swiftui": 0.}
    for theme, backend, scale, study in product(("light", "dark"), ("x11", "wayland"), (1, 2), CROPS):
        key = f"{theme}/{backend}-{scale}/{study}"
        names = MATERIAL if study == "material" else DRAG
        # Keep a single lossless strip per pair. Each backend has to reproduce it.
        stem = f"{theme}-{scale}-{study}"
        if not recorded:
            pixels, data = collect(source/key, scale, study, names)
            if backend == "x11":
                Image.fromarray(pixels).save(output/f"{stem}.png", optimize=True)
            rows[key] = dict(rgb=sha256(pixels).hexdigest(), **data)
        row = rows[key]
        strip = read_rgb(output, stem)
        assert sha256(strip.astype(np.uint8)).hexdigest() == row["rgb"], (key, "desktop pixels")
        left, top, right, bottom = CROPS[study]
        assert strip.shape == ((bottom-top)*scale*len(names), (right-left)*scale, 3), key
        frames = dict(zip(names, np.split(strip, len(names))))
        try:
            scores = grade(study, frames, row, theme, scale)
        except AssertionError as e:
            raise AssertionError(key) from e
        if scores:
            if recorded:
                assert row["errors"] == scores, key
            row["errors"] = scores
            for renderer, presets in scores.items():
                maxima[renderer] = max(maxima[renderer], *(max(r.values()) for r in presets.values()))
    if not recorded:
        index.write_text(json.dumps(rows, indent=2)+"\n")
    print(f"{len(rows)} Linux preference windows passed. Worst regional RGB MAE out of 255", maxima)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check-recorded", action="store_true")
    mode.add_argument("--output", type=Path)
    args = parser.parse_args()
    verify(args.directory, args.output or args.directory, args.check_recorded)
