#!/usr/bin/env python3
"""Check scroll positions, bar treatments and inspector geometry in rendered frames."""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
RECORD = ROOT / "evidence/interaction/scroll-bars"
STEPS = [s.split(":")[0] for s in (ROOT / "ports/scroll_bars.steps").read_text().splitlines()]
PALETTE = np.array([(33, 126, 146), (216, 118, 57), (101, 87, 162),
                    (193, 78, 117), (50, 134, 99), (70, 102, 170)])
WIDTH = dict(inspect=200, drag=240, left=248, right=240, minimum=164, maximum=280,
             reopen=280, leading=280, **{"rtl-drag": 228})
TUNE = ("faint", "dense", "opaque", "transparent", "bounded", "bare", "fade", "reset")


def rgb(path):
    with Image.open(path) as image:
        return np.asarray(image.convert("RGB"))


def check_access(step, controls, width):
    rows = {c["name"]: c for c in controls}
    assert len(rows) == len(controls) and {"Details", "Top"} <= rows.keys(), (step, controls)
    assert ("Resize inspector" in rows) == bool(width), (step, controls)
    if width:
        rule = rows["Resize inspector"]
        assert rule["role"] == "separator" and abs(rule["width"] - width) < 1, (step, rule)
        assert (rule["minimum"], rule["maximum"], rule["step"]) == (164, 280, 8), rule
        assert rows["Glass strength"]["role"] == "slider" and rows["Opaque"]["role"] == "toggle button"
        if step in ("inspect", "faint", "dense", "reset"):
            expected = {"faint": .15, "dense": .85}.get(step, .5)
            allowance = .051 if step in ("faint", "dense") else .01
            assert abs(rows["Glass strength"]["value"] - expected) < allowance, (step, rows)
    else:
        assert not {"Done", "Glass strength", "Opaque"}.intersection(rows), (step, rows)
    target = None
    if step in ("inspect", "leading", "reopen"):
        target = "Done"
    elif step in WIDTH:
        target = "Resize inspector"
    elif step in ("dismiss", "done", "close"):
        target = "Details"
    if target:
        assert [c["name"] for c in controls if c["focused"]] == [target], (step, controls)


def check_run(folder, dark, linux=False, expected_scale=None):
    conditions = folder / "conditions.json"
    mac = json.loads(conditions.read_text()) if conditions.exists() else None
    reduced = mac and mac["middle.png"]["reduceTransparency"]
    if (folder / "observations.json").exists():
        states = json.loads((folder / "observations.json").read_text())["states"]
        assert [row["state"] for row in states] == STEPS
        assert all(row["dpi"] == 96 and row["size"] == [720, 400] and row["windows"] == 1
                   for row in states), folder
    controls = {}
    if linux:
        history = json.loads((folder / "tree.json").read_text())
        controls = {h["step"]: h["controls"] for h in history}
        assert len(controls) == len(history)
    steps = STEPS.copy()
    if linux:
        steps[steps.index("drag"):steps.index("drag")] = TUNE
        steps.extend(("lazy-wheel", "lazy-return", "eager-start", "eager-wheel", "eager-return",
                      "eager-across-start", "eager-across-wheel", "eager-across-return"))
        assert list(controls) == steps, folder
    base = np.array([30]*3 if dark else [255]*3)
    panel = [37, 37, 40] if dark else [243, 243, 245]
    edges = {}
    widths = {}
    for step in steps:
        frame = rgb(folder / (step + ".png"))
        scale = frame.shape[1] / 720
        if mac:
            desc = mac[step + ".png"]
            assert desc["keyWindow"] and desc["applicationActive"] and desc["scale"] == scale
            assert desc["reduceTransparency"] == reduced and ("Dark" in desc["appearance"]) == dark
            # AppKit includes the title bar above the captured content.
            assert frame.shape[0] == 432 * scale, (folder, step, frame.shape)
            frame = frame[int(32*scale):]
        assert frame.shape[0] == 400 * scale and (not expected_scale or scale == expected_scale), folder

        def pixel(x, y):
            return frame[int(y*scale), int(x*scale)].astype(int)

        def expect(x, y, color):
            actual = pixel(x, y)
            assert abs(actual-color).max() <= 3, (folder, step, x, y, actual, color)

        width = 200 if step in TUNE else WIDTH.get(step, 0)
        rtl = step in ("leading", "rtl-drag")
        if linux:
            check_access(step, controls[step], width)
        # Count the flat panel at a height below every control. Also check
        # which edge owns it and the sample selected before the covered click.
        line = frame[int(324*scale)].astype(int)
        painted = (abs(line-panel).max(axis=1) <= 2).sum() / scale
        # Keyboard focus paints a three-point highlight inside the pane.
        if step in ("left", "right", "minimum", "maximum"):
            painted += 3
        assert abs(painted-width) <= 2, (folder, step, painted, width)
        if width:
            widths[step] = round(float(painted), 2)
            x = width/2 if rtl else 720-width/2
            expect(x, 324, panel)
            expect(x, 72, PALETTE[4])

        horizontal = step in ("horizontal", "across", "far", "back") or step.startswith("eager-across")
        # Derive the offset from the unobstructed viewport and each requested
        # anchor. Sample the entire unobstructed row/column away from text.
        if horizontal:
            first, stop, stride = 96, 624, 120
            offset = {"across": 16*120-204, "far": 48*120-528}.get(step, 0)
        else:
            first, stop, stride = 56, 356, 40
            offset = 16*40-130
            if step == "end":
                offset = 48*40-300
            elif step in ("start", "restored", "vertical") or step.startswith(("lazy-", "eager-")):
                offset = 0
            marker = width+22 if rtl else 21
            expect(marker, 28, [0, 204, 255])
            expect(marker, 378, [255, 149, 0])
        if step.endswith("-wheel"):
            offset = 69
        column = 438 if rtl else 150
        for pos in range(first+2, stop-1, 2):
            cell, within = divmod(pos-first+offset, stride)
            if 2 <= within <= stride-2:
                x, y = (pos, 70) if horizontal else (column, pos)
                expect(x, y, PALETTE[cell % 6])
        if horizontal:
            if offset == 0:
                expect(94, 70, base)
            elif step == "far":
                expect(626, 70, base)
        else:
            if offset == 0:
                expect(column, 54, base)
            elif step == "end":
                expect(column, 358, base)
            edges[step] = np.array([pixel(column, y) for y in (8, 48, 364, 392)])
    # All samples lie over the same four swatches. A transparent edge
    # preserves them. A soft edge fades more toward each outer boundary.
    bare = PALETTE[[5, 0, 2, 3]]
    assert abs(edges["hidden"]-bare).max() <= 3, folder
    assert abs(edges["middle"]-edges["soft"]).max() <= 2, folder
    fade = (abs(edges["soft"]-bare).sum(axis=1) / abs(base-bare).sum(axis=1))
    assert abs(edges["solid"]-edges["solid"][0]).max() <= 3, folder
    if reduced:
        for name in ("middle", "hard", "soft", "clear"):
            assert abs(edges[name]-bare).max() <= 3, (folder, name, edges[name])
    else:
        assert min(fade[0], fade[3]) > max(fade[1], fade[2]) + .25, (folder, fade)
        for region in (slice(0, 2), slice(2, 4)):
            hard = edges["hard"][region]
            for other in ("soft", "hidden", "solid"):
                assert abs(hard-edges[other][region]).max() > 8, (folder, other, region)
    if linux:
        for n in (0, 3):
            assert abs(edges["dense"][n]-base).sum()+10 < abs(edges["faint"][n]-base).sum(), folder
        for a, b in (("bare", "hidden"), ("dense", "transparent"), ("dense", "fade"),
                     ("inspect", "reset"), ("opaque", "solid")):
            assert abs(edges[a]-edges[b]).max() <= 3, (folder, a, b, edges[a], edges[b])
        assert abs(edges["bounded"]-edges["dense"]).max() > 8, folder
    print(folder, len(steps), "frames, outer fade", fade[[0, 3]].round(2), "drag widths",
          widths["drag"], widths["rtl-drag"])


def check_linux(root):
    for s in ("1", "1.25", "1.5", "2"):
        check_run(root / "x11" / s, False, True, float(s))
    for theme in ("light", "dark"):
        for s in ("1", "2"):
            check_run(root / "wayland" / theme / s, theme == "dark", True, float(s))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--linux", type=Path)
    mode.add_argument("--desktop", type=Path)
    args = parser.parse_args()
    if args.linux:
        check_linux(args.linux)
    elif args.desktop:
        for theme in ("light", "dark"):
            check_run(args.desktop / theme, theme == "dark")
    else:
        check_linux(RECORD / "linux")
