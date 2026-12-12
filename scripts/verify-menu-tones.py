#!/usr/bin/env python3
"""Measure the solid menu face, two outer pixels and full rounded panel at 1×."""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image


# Freeze this split before inspecting the validation captures. The repeated
# black swatch only checks that the previous tint disappears on a redraw.
ANCHORS = "000000 202020 606060 a0a0a0 e0e0e0 ffffff ff0000 00ff00 0000ff".split()
VALIDATION = "252830 eee7d6 a3617a d59f36 4261c7 388fa3".split()
SWATCHES = ANCHORS + VALIDATION + [ANCHORS[0]]
STEPS = {"rest": "388fa3"}
for index, color in enumerate(SWATCHES):
    for phase in ("closed", "open"):
        STEPS[f"{phase}-{index:02d}-{color}"] = color
STEPS["finish"] = "000000"
# Fixed SwiftUI root at (93,105), 157 × 165 pt. Use pixel centers and
# exclude desktop shadows, which the native window capture omits.
Y, X = np.indices((165, 157)) + 0.5
DEPTH = 13 - np.hypot(np.maximum(abs(X-78.5)-65.5, 0), np.maximum(abs(Y-82.5)-69.5, 0))
PANEL = DEPTH >= 0
RIM = PANEL & (DEPTH < 2)
FACE = np.s_[9:123, 117:129]  # clear of text, chevrons, divider and border


def require(condition, detail):
    if not condition:
        raise ValueError(detail)


def read(path, theme):
    receipt = json.loads((path/"events.json").read_text())
    for key, expected in dict(sweep="menu-tones", key=True, scale=1, dark=theme == "dark",
                              increaseContrast=False, keyboardNavigation=False,
                              reduceMotion=True, reduceTransparency=True).items():
        require(receipt[key] == expected, f"{path} unexpected {key}")
    require([row["name"] for row in receipt["events"]] == list(STEPS), f"{path} event order")
    require({p.stem for p in path.glob("*.png")} == STEPS.keys(), f"{path} frames")
    retries = receipt.get("backdropRetries", {})
    for name, count in retries.items():
        require(name in STEPS and name.startswith("closed-") and count in (1, 2, 3),
                f"{path} invalid backdrop retry")
    panels = []
    for row in receipt["events"]:
        name = row["name"]
        source = path/f"{name}.png"
        require(row["actions"] == row["selection"] == 0 and not row["focused"], f"{source} interaction")
        with Image.open(source) as image:
            require(image.size == (640, 340), f"{source} size")
            frame = np.array(image.convert("RGB"), dtype=np.int16)
        expected = list(bytes.fromhex(STEPS[name]))
        require(abs(frame[180:200, 450:480]-expected).max() <= 1, f"{source} backdrop")
        panel = frame[105:270, 93:250]
        if not name.startswith("open-"):
            require(abs(panel-expected).max() <= 1, f"{source} stale panel")
            continue
        face = panel[FACE]
        require(np.ptp(face, axis=(0, 1)).max() <= 1, f"{source} uneven face")
        # Also detect a missing panel on backgrounds close to the face color.
        delta = panel[8:28, 15:113] - face[0, 0]
        ink = delta if theme == "dark" else -delta
        require((ink.min(axis=2) > 110).sum() >= 25, f"{source} missing first command")
        panels.append(panel.copy())
    require(np.array_equal(panels[0][PANEL], panels[-1][PANEL]), f"{path} black did not repeat")
    return receipt["os"], panels[:-1], retries


def compare(root, theme):
    os, reference, swift_retries = read(root/theme/"swiftui", theme)
    platform, actual, gpui_retries = read(root/theme/"gpui", theme)
    require(platform == os, f"{theme} different operating systems")
    rows = {}
    for color, a, b in zip(SWATCHES[:-1], reference, actual):
        error = abs(a-b)
        rows[color] = dict(swiftui=a[FACE][0, 0].tolist(), gpui=b[FACE][0, 0].tolist(),
                           face=round(float(error[FACE].mean()), 4),
                           rim=round(float(error[RIM].mean()), 4),
                           panel=round(float(error[PANEL].mean()), 4))

    def summarize(colors):
        return {key: round(float(np.mean([rows[color][key] for color in colors])), 3)
                for key in ("face", "rim", "panel")}

    return dict(os=os, retries=dict(swiftui=swift_retries, gpui=gpui_retries),
                anchors=summarize(ANCHORS), validation=summarize(VALIDATION), colors=rows)


def check(result, theme):
    # Absolute errors in 8-bit RGB. Never let a good average hide a missing
    # swatch or the old uniform gray fallback on an individual background.
    for color, row in result["colors"].items():
        require(max(abs(x-y) for x, y in zip(row["gpui"], row["swiftui"])) <= 2,
                f"{theme} {color} face")
    for group in ("anchors", "validation"):
        for key, limit in dict(face=1, rim=6, panel=10).items():
            require(result[group][key] <= limit, f"{theme} {group} {key} exceeds {limit}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--check-recorded", action="store_true")
    parser.add_argument("--baseline", action="store_true", help="measure the original uniform gray panels")
    args = parser.parse_args()
    report = {theme: compare(args.root, theme) for theme in ("light", "dark")}
    path = args.root/"results.json"
    if args.check_recorded:
        require(json.loads(path.read_text()) == report, f"{path} changed")
    else:
        path.write_text(json.dumps(report, indent=2)+"\n")
    for theme, result in report.items():
        print("Menu tones", theme, "six validation colors, RGB MAE", result["validation"])
        if args.baseline:
            level = 248 if theme == "light" else 52
            require(all(row["gpui"] == [level]*3 for row in result["colors"].values()),
                    f"{theme} unexpected baseline")
        else:
            check(result, theme)
