#!/usr/bin/env python3
"""Read the two date selections from the painted calendars and check the Linux accessibility tree."""
import argparse
import calendar
import datetime
import io
import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageCms

ROOT = Path(__file__).resolve().parents[1]
ARCHIVE = ROOT / "evidence/interaction/almanac"
STEPS = [line.split(":")[0] for line in (ROOT/"ports/almanac.steps").read_text().splitlines()]
HELP = {"help", "keyboard"}
MENU = {"menu", "reopen", "find"}


def load(path):
    return json.loads(path.read_text())


def rgb(path):
    with Image.open(path) as image:
        out = image.convert("RGB")
        if "icc_profile" in image.info:
            profile = ImageCms.getOpenProfile(io.BytesIO(image.info["icc_profile"]))
            out = ImageCms.profileToProfile(out, profile, ImageCms.createProfile("sRGB"))
        return np.asarray(out)


def until(step, *changes):
    """Look up the most recent expected change, independently of the app."""
    for start, value in reversed(changes):
        if STEPS.index(step) >= STEPS.index(start):
            return value
    raise ValueError(step)


def expected(step):
    single = until(step, ("winter", 131), ("leap", 229), ("earlier", 227), ("first", 301),
                   ("commit", 315), ("february", 201), ("narrow", 205), ("spring", 430), ("reset", 131))
    sessions = until(step, ("winter", [206, 221]), ("remove", [221]), ("add", [213, 221]),
                     ("extra", [213, 215, 221]), ("session", [213, 215, 221, 315]),
                     ("toggle", [213, 215, 216, 221, 315]), ("narrow", [213, 215, 216, 221]),
                     ("spring", [506, 521]), ("reset", [206, 221]))
    left = until(step, ("winter", 1), ("browse", 2), ("march", 3), ("return", 2),
                 ("cross", 3), ("previous", 2), ("spring", 4), ("reset", 1))
    right = until(step, ("winter", 2), ("next", 3), ("retained", 2), ("spring", 5), ("reset", 2))
    return (left, [single]), (right, sessions)


def display_date(n):
    return datetime.date(2024, *divmod(n, 100))


def label(n):
    return display_date(n).strftime("%B %-d, %Y")


def coordinates(step, panel, month, day):
    # Python's calendar uses Monday 0. The first layout shows Sunday first.
    sunday = not until(step, ("winter", False), ("week", True), ("reset", False))
    rtl = until(step, ("winter", False), ("mirror", True), ("reset", False))
    offset = (calendar.weekday(2024, month, 1) + sunday) % 7
    row, col = divmod(offset + day - 1, 7)
    return 58 + panel*332 + (6-col if rtl else col)*40, 193 + row*38


def selections(frame, step, panel, month, scale):
    # The accent fills the center of a selected control. A navigation ring
    # alone does not. Check unused slots too, including the sixth row.
    cells = {coordinates(step, panel, month, d): month*100+d
             for d in range(1, calendar.monthrange(2024, month)[1]+1)}
    chosen = []
    for y in range(193, 384, 38):
        for col in range(7):
            x = 58 + panel*332 + col*40
            tile = frame[(y-14)*scale:(y+14)*scale, (x-14)*scale:(x+14)*scale]
            r, g, b = tile.astype(np.int16).transpose(2, 0, 1)
            area = ((b-r > 130) & (b > 180) & (g < 185)).sum()/scale**2
            if area > 350:
                assert (x, y) in cells, (step, panel, x, y)
                chosen.append(cells[x, y])
    return sorted(chosen)


def check_tree(row, step):
    assert not row["assisted"]
    controls = row["controls"]
    days = [n for n in controls if n["role"] == "toggle button"]
    narrow = until(step, ("winter", False), ("narrow", True), ("spring", False))
    lo, hi, unavailable = (424, 615, {514, 528}) if step == "spring" else (124, 315, {214, 228})
    if narrow:
        lo, hi = 205, 224
    expected_tree = []
    for month, selected in expected(step):
        for d in range(1, calendar.monthrange(2024, month)[1]+1):
            n = month*100+d
            expected_tree.append((label(n), lo <= n <= hi and n not in unavailable, n in selected))
    actual = [(d["name"], d["enabled"], d["checked"]) for d in days]
    assert actual == expected_tree, (step, len(actual), next(((a,b) for a,b in zip(actual,expected_tree) if a != b), None))
    assert [c["name"] for c in controls if c["role"] == "dialog"] == (["Calendar help"] if step in HELP else [])
    assert [c["name"] for c in controls if c["role"] == "menu item"] == (
        ["Winter studio", "Spring studio"] if step in MENU else [])
    focus = until(step, ("winter", "Winter studio"), ("browse", 229), ("march", 315), ("return", 229),
                  ("leave", "Previous month"), ("reenter", 229), ("back", 227), ("forward", 229),
                  ("cross", 301), ("last", 315), ("previous", 215), ("home", 201), ("remove", 206),
                  ("add", 213), ("skip", 215), ("next", 315), ("retained", 215), ("mirrored", 216),
                  ("help", "Done"), ("dismiss", "Calendar help"), ("keyboard", "Done"),
                  ("outside", "Calendar help"), ("menu", "Winter studio"), ("find", "Spring studio"),
                  ("reset", "Winter studio"))
    if isinstance(focus, int):
        focus = label(focus)
    focused = [c["name"] for c in controls if c["focused"]]
    assert focused == [focus], (step, focused, focus)
    return focus


def replay(folder, host, scale):
    mac = host == "mac"
    print(host, scale, flush=True)
    if mac:
        conditions = load(folder/"conditions.json")
        rows = [dict(state=k, title=title, windows=int(count), window=wid) for k, title, count, wid in
                (line.split("\t") for line in (folder/"windows.tsv").read_text().splitlines())]
    else:
        data = load(folder/"observations.json")
        rows = data["states"] if host == "windows" else data
    assert [r["state"] for r in rows] == STEPS
    assert len({r["window"] for r in rows}) == 1
    frames, result, focus = {}, {}, {}
    for row in rows:
        step = row["state"]
        assert row["title"] == "Almanac" and row["windows"] == 1, row["title"]
        if mac:
            info = conditions[step + ".png"]
            assert info["applicationActive"] and info["keyWindow"] and info["scale"] == scale
        elif host == "windows":
            assert row["dpi"] == 96 and row["size"] == [688, 484]
        else:
            focus[step] = check_tree(row, step)
        frame = rgb(folder/(step+".png"))[32 if mac else 0:]
        assert frame.shape == (484*scale, 688*scale, 3)
        frames[step] = frame
        found = []
        for panel, (month, selected) in enumerate(expected(step)):
            if panel and step in HELP:
                found.append(None)  # obscured by the Help popover
                continue
            picked = selections(frame, step, panel, month, scale)
            visible = [d for d in selected if d//100 == month]
            assert picked == visible, (host, scale, step, panel, picked, visible)
            found.append([display_date(n).isoformat() for n in picked])
        result[step] = dict(arrival=found[0], sessions=found[1])

    def difference(a, b, box):
        x, y, right, bottom = [i*scale for i in box]
        one, two = [frames[n][y:bottom, x:right].astype(np.int16) for n in (a,b)]
        return float((abs(one-two).max(2)>12).sum())/scale**2

    metrics = {}
    for name, box, a, b, minimum in [
        ("firstCalendar", (26, 91, 330, 413), "clear", "frost", 2000),
        ("secondCalendar", (358, 91, 662, 413), "clear", "frost", 2000),
        ("titleMenu", (20, 50, 122, 96), "menu", "cancel", 450),
        ("typeahead", (20, 50, 122, 96), "find", "reopen", 250),
        ("pointerHelp", (390, 68, 658, 230), "help", "dismiss", 5000),
        ("keyboardHelp", (390, 68, 658, 230), "keyboard", "outside", 5000),
        ("newTerm", (22, 12, 120, 40), "spring", "reset", 60),
    ]:
        value = difference(a, b, box)
        assert value > minimum, (host, name, value)
        metrics[name] = value
    for a, b in [("winter","reset"), ("last","limit"), ("dismiss","outside"), ("menu","reopen")]:
        assert difference(a,b,(24,88,664,416)) < 10, (host, a,b,difference(a,b,(24,88,664,416)))
    return dict(frames=len(rows), scale=scale, visibleDates=result, changedAreaPt2=metrics, focus=focus)


def verify(folder, host):
    if host=="linux":
        return {f"{name}/{scale}": replay(folder/name/str(scale), name, scale)
                for name in ("x11","wayland") for scale in (1,2)}
    return replay(folder,host,1)


if __name__ == "__main__":
    p=argparse.ArgumentParser(description=__doc__)
    args=p.add_mutually_exclusive_group()
    args.add_argument("--linux",type=Path)
    args.add_argument("--desktop",type=Path)
    args.add_argument("--write",action="store_true")
    opt=p.parse_args()
    if opt.linux:
        verify(opt.linux,"linux")
    elif opt.desktop:
        verify(opt.desktop,"mac" if (opt.desktop/"conditions.json").exists() else "windows")
    else:
        for name in ("linux","windows","mac"):
            folder=ARCHIVE/name
            data=verify(folder,name)
            summary=folder/"results.json"
            if opt.write:
                summary.write_text(json.dumps(data,indent=2)+"\n")
            else:
                assert data==load(summary),name
