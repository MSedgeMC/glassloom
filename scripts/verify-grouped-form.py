#!/usr/bin/env python3
"""Regrade grouped settings from real desktop images and Linux AT-SPI snapshots."""
from functools import partial

import numpy as np

from studio_capture import ROOT, changes_at, load, read_rows, rgb, run, step_list

ARCHIVE = ROOT / "evidence/interaction/preferences"
STEPS = step_list("preferences")
until = partial(changes_at, STEPS)
MARKERS = ("markers", "narrow", "reverse", "reverse-wide", "forward")
PREVIEWS = "Show notification previews on the lock screen"


def boxes(mask, scale):
    # Discard isolated subpixel text fringes before measuring solid tiles.
    lines = np.flatnonzero(mask.sum(axis=1) >= 12*scale)
    bands = np.split(lines, np.flatnonzero(np.diff(lines) != 1) + 1)
    assert len(bands) == 3, "missing or extra form row"
    bounds = []
    for band in bands:
        x = np.flatnonzero(mask[band].sum(axis=0) > len(band)/2)
        bounds.append([float(v / scale) for v in (x.min(), band.min(), x.max()+1, band.max()+1)])
    return bounds


def markers(frame, scale):
    r, g, b = frame.astype(np.int16).transpose(2, 0, 1)
    return dict(labels=boxes((r-g > 90) & (r-b > 90), scale),
                values=boxes((b-r > 90) & (b-g > 65), scale))


def check_layout(frames, scale):
    layouts = {step: markers(frames[step], scale) for step in MARKERS}
    assert layouts["markers"] == layouts["forward"], "failed to restore the wide layout"
    for step, layout in layouts.items():
        narrow = step in ("narrow", "reverse")
        mirrored = step in ("reverse", "reverse-wide")
        left = 213 if narrow else 100
        right = 640 - left
        for i, (label, value) in enumerate(zip(layout["labels"], layout["values"], strict=True)):
            first, last = (value, label) if mirrored else (label, value)
            assert first[0] == left and last[2] == right, (step, i, first, last)
            assert label[2] - label[0] == [72, 186, 92][i]
            assert label[3] - label[1] == [12, 16, 14][i]
            assert value[2] - value[0] == [54, 96, 120][i] and value[3] - value[1] == 24
            if narrow and i in (1, 2):
                assert value[1] - label[3] == 8, (step, label, value)
            else:
                assert last[0] - first[2] >= 8 and label[1] == value[1]
            if i:
                assert min(label[1], value[1]) > layout["values"][i-1][3]
    for plain, mirror in [("markers", "reverse-wide"), ("narrow", "reverse")]:
        for key in ("labels", "values"):
            assert layouts[mirror][key] == [[640-x1, y0, 640-x0, y1]
                                            for x0, y0, x1, y1 in layouts[plain][key]]
    return layouts


def check_access(row):
    step = row["state"]
    assert not row["assisted"]
    controls = row["controls"]
    expected = until(step, ("wide", "Preferences"), ("switch", PREVIEWS), ("stepper", "Repeat alerts"),
                     ("tone", "Notification sound"), ("volume", "Alert volume"), ("markers", "Preferences"),
                     ("focus-switch", PREVIEWS), ("forward-tab", "Repeat alerts"), ("back-tab", PREVIEWS))
    focused = [n["name"] for n in controls if n["focused"]]
    assert focused == [expected], (step, focused, expected)
    if step in MARKERS:
        assert [n["role"] for n in controls] == ["frame"], (step, controls)
        return expected
    visible = [n for n in controls if n["role"] not in ("frame", "panel")]
    assert [n["name"] for n in visible] == [PREVIEWS, "Repeat alerts", "Bell", "Drop", "Ping", "Alert volume"]
    assert [n["role"] for n in visible] == ["toggle button", "spin button", *["radio button"]*3, "slider"]
    assert all(n["enabled"] for n in visible)
    switch = until(step, ("wide", True), ("hidden", False), ("shown", True), ("mirrored-off", False),
                   ("pointer", True), ("pointer-back", False))
    assert visible[0]["checked"] == switch, step
    assert visible[1]["value"] == (2 if step in ("twice", "small") else 1), step
    assert [n["name"] for n in visible[2:5] if n["checked"]] == [until(step, ("wide", "Bell"), ("drop", "Drop"))]
    expected_volume = 0.6 if step in ("louder", "material") else 0.5
    assert abs(visible[-1]["value"] - expected_volume) < 1e-6, step
    return expected


def check_edits(frames, scale, host):
    def area(before, after, bounds):
        x0, y0, x1, y1 = (n*scale for n in bounds)
        start, end = [frames[k][y0:y1, x0:x1].astype(np.int16) for k in (before, after)]
        return float((np.abs(start-end).max(axis=-1) > 18).sum()) / scale**2

    # Check the actual controls and independent footer updates. A tree can
    # already report a committed value while the compositor shows the old one.
    areas = {}
    for a, b, region, minimum in [
        ("switch", "hidden", (472, 102, 551, 159), 500),
        ("compact", "shown", (356, 100, 443, 179), 500),
        ("mirrored", "mirrored-off", (198, 108, 285, 187), 500),
        ("stepper", "twice", (185, 213, 456, 290), 90),
        ("small", "once", (185, 208, 456, 271), 90),
        ("tone", "drop", (185, 274, 456, 383), 800),
        ("volume", "louder", (282, 370, 380, 458), 80),
        ("material", "softer", (282, 370, 380, 458), 80),
        ("restored", "pointer", (472, 102, 551, 159), 500),
        ("pointer", "pointer-back", (472, 102, 551, 159), 500),
    ]:
        changed = area(a, b, region)
        assert changed > minimum, (a, b, changed)
        areas[b] = changed
    # The slider keeps its own value and focus as the section material changes.
    assert area("louder", "material", (205, 113, 433, 371)) > 90
    assert area("volume", "plain", (183, 66, 457, 480)) < 50, "material edit leaked"
    assert area("restored", "pointer-back", (65, 64, 570, 440)) < 50, "pointer did not restore switch"
    # AppKit may leave Tab with the system when keyboard navigation is off.
    # Report that difference without claiming an unobserved focus transition.
    focus_region = (476, 110, 550, 198)
    areas["forward-tab"] = area("focus-switch", "forward-tab", focus_region)
    if host != "mac":
        assert areas["forward-tab"] > 500, host
    assert area("focus-switch", "back-tab", focus_region) < 8
    # The legend must stay below the large text layout.
    assert area("wide", "large", (0, 492, 640, 536)) == 0
    return areas


def replay(folder, host, scale):
    rows, conditions = read_rows(folder, host, STEPS)
    frames, focus = {}, {}
    for row in rows:
        step = row["state"]
        assert row["title"] == "Preferences" and row["windows"] == 1
        if host == "mac":
            info = conditions[step+".png"]
            assert info["keyWindow"] and info["applicationActive"] and info["scale"] == scale
        elif host == "windows":
            assert row["size"] == [640, 536] and row["dpi"] == 96
        else:
            focus[step] = check_access(row)
        frame = rgb(folder/(step+".png"))[32 if host == "mac" else 0:]
        assert frame.shape == (536*scale, 640*scale, 3), (host, step, frame.shape)
        frames[step] = frame
    result = dict(frames=len(rows), scale=scale, focus=focus, layout=check_layout(frames, scale),
                  changedAreaPt2=check_edits(frames, scale, host))
    print(f"{host} {scale}× · {len(rows)} frames, control edits and grouped layout passed")
    return result


def compare_native(folder, layout):
    info = load(folder/"conditions.json")
    assert info["keyWindow"] and info["scale"] == 1 and "Dark" not in info["appearance"]
    native = {step: markers(rgb(folder/(step+".png")), 1) for step in MARKERS}
    for step in ("markers", "reverse-wide", "forward"):
        assert native[step] == layout[step], (step, native[step], layout[step])
    for step in ("narrow", "reverse"):
        # At 274 pt, SwiftUI clips the second fixed label. Glassloom keeps
        # the full width and puts the control below, adding 16+8 pt of height.
        reference = native[step]
        actual = layout[step]
        assert reference["labels"][0] == actual["labels"][0]
        assert reference["values"][0] == actual["values"][0]
        label = reference["labels"][1]
        assert label[2]-label[0] == 118
        for key in ("labels", "values"):
            assert [v+d for v, d in zip(reference[key][2], [0, 24, 0, 24])] == actual[key][2]
    return native


def verify(folder, host):
    if host == "linux":
        data = {f"{backend}/{scale}": replay(folder/backend/str(scale), backend, scale)
                for backend in ("x11", "wayland") for scale in (1, 2)}
        for item in data.values():
            assert item["layout"] == data["x11/1"]["layout"]
            assert item["focus"] == data["x11/1"]["focus"]
        return data
    result = replay(folder, host, 1)
    if host == "mac":
        result["swiftui"] = compare_native(folder/"swiftui", result["layout"])
    return result


if __name__ == "__main__":
    run(ARCHIVE, verify)
