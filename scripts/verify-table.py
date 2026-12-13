"""Compare painted rows, headers, selection and scrolling with the SwiftUI replay."""
import argparse
import json
from pathlib import Path

import numpy as np

from fixture import read_rgb

REPO = Path(__file__).resolve().parents[1]
ROOT = REPO / "evidence/interaction/table"
STEPS = [line.split(":")[0] for line in (REPO / "reference/interaction/table.steps").read_text().splitlines()]
EXTRA = ["thumb-top", "thumb-bottom", "range", "unextend"]
NAMES = [None, "Albums", "Cascade", "Dawn", "Fields", "Glass", "Harbor", "Moss", "North",
         "Orbit", "Pine", "Rain", "Surf", "Wind", "Blue Hour", "Echo"]
NUMERIC = [10, 5, 13, 12, 7, 3, 11, 8, 6, 2, 9, 4, 1]
SELECTIONS = [0, 1, 1, 14, 15, 1, 1, 2, 2, 2, 2, 2, 2, 2, 14, 14, 8, 9, 10, 11, 12, 13, 13, 12]
OPEN = {"expanded", "child", "sibling", "ancestor", "open-click", "choose"}


def read(folder, steps):
    states = json.loads((folder / "states.json").read_text())
    assert [s["state"] for s in states] == steps, folder
    return states


def order(name):
    if name in ("numeric", "reverse"):
        return NUMERIC if name == "numeric" else NUMERIC[::-1]
    return [1, 14, 15, *range(2, 14)] if name in OPEN else list(range(1, 14))


def pixels(folder, name, ref, scale, dark, selected):
    image = read_rgb(folder, name)
    # The GPUI Mac window includes a title bar. All probes use content coordinates.
    height, width = round(328 * scale), round(560 * scale)
    assert image.shape[1] == width and image.shape[0] == height + (32 if folder.name == "gpui" else 0), folder
    image = image[-height:]
    assert (image[round(77 * scale), round(185 * scale), 0] < 70) == dark, (folder, name, "theme")
    y = round(77 * scale)
    for edge in ref["columns"]:
        # Locate the header divider itself, independently of reported widths.
        x = round(edge * scale)
        rule = image[y-3:y+4, x-3:x+2, 0]
        assert np.abs(rule - image[y, round(150 * scale), 0]).min(axis=0).max() >= 12, (folder, name, edge)

    rows = order(name)
    shown = []
    first = ref["firstCenter"]
    line = image[:, round(190 * scale)]
    blue = (line[:, 0] < 45) & (line[:, 1] > 55) & (line[:, 2] > 160)
    expected_blue = np.zeros(height, dtype=bool)
    for index, row in enumerate(rows):
        center = first + index * ref["pitch"]
        start, end = max(92, center - 12), min(328, center + 12)
        if end <= start:
            continue
        shown.append(row)
        if row in selected:
            expected_blue[round(start * scale):round(end * scale)] = True
        # Each custom cell encodes its row ID in the blue channel. Verify its
        # vertical edges, including partially clipped cells, and the child indent.
        x = round((44 if row in (14, 15) else 31) * scale)
        a, b = round(start * scale), round(end * scale)
        ink = image[a:b, x]
        marker = np.flatnonzero(np.abs(ink - [242, 46, row * 16]).max(axis=1) <= 5) + a
        bounds = [round(max(92, center-6) * scale), round(min(328, center+6) * scale)]
        assert len(marker) and max(abs(marker[0]-bounds[0]), abs(marker[-1]+1-bounds[1])) <= 2, (
            folder, name, row, "marker", marker, bounds)
    assert (blue[round(92*scale):] != expected_blue[round(92*scale):]).sum() <= 4, (folder, name, "highlight")
    knob = image[:, round(551 * scale), 0]
    thumb = np.flatnonzero((knob > 80) & (knob < 180) & (np.arange(height) >= 92*scale))
    assert len(thumb), (folder, name, "scrollbar")
    return shown, [round(int(thumb[0])/scale, 2), round((int(thumb[-1])+1)/scale, 2)]


def accessibility(row, shown, selected, widths, scale, windows):
    name = row["state"]
    labels = [NAMES[i] for i in shown]
    headers = ["Title", "Genre", "Tracks"]
    headers[2 if row["column"] == "tracks" else 0] += ", descending" if row["descending"] else ", ascending"
    nodes = row["nodes"]
    if windows:
        assert row["role"] == 50028 and row["focused"] == (name != "initial"), name
        assert [n["label"] for n in nodes] == headers + labels, (name, nodes)
        assert [n["width"] for n in nodes[:3]] == widths, name
    else:
        def names(role):
            return [n["label"] for n in nodes if n["role"] == role]

        assert names("tree table") == ["Releases"] and names("column header") == headers, name
        assert names("table row") == labels and names("table cell")[::3] == labels, name
        assert [n["label"] for n in nodes if n["selected"]] == [NAMES[i] for i in shown if i in selected], name
        button = "Collapse Albums" if name in OPEN else "Expand Albums"
        assert names("button") == ([button] if 1 in shown else []), name
        target = NAMES[row["selection"]] if row["selection"] in shown else "Releases"
        assert row["focus"] == ([] if name == "initial" else [target]), (name, row["focus"])
    if name in ("next", "numeric", "reverse", "restored"):
        label, top = row["retained"]
        assert label == "Cascade" and abs(top - (33 + 24 * shown.index(2)) * scale) <= 1, (name, top)


def verify(folder, reference, backend, dark=False, scale=1):
    native = read(reference, STEPS)
    assert [s["selection"] for s in native] == SELECTIONS, reference
    steps = STEPS + EXTRA if backend in ("x11", "wayland") else STEPS
    actual = read(folder, steps)
    if backend == "mac":
        conditions = json.loads((folder / "conditions.json").read_text())
        for name in steps:
            sample = conditions[name + ".png"]
            assert sample["applicationActive"] and sample["mainWindow"] and sample["keyWindow"], name
            assert sample["scale"] == scale and ("Dark" in sample["appearance"]) == dark, name
    if backend == "windows":
        windows = json.loads((folder / "observations.json").read_text())["states"]
        assert [r["state"] for r in windows] == steps and len({r["window"] for r in windows}) == 1
        assert all(r["title"] == "Glass table" and r["dpi"] == 96 and r["windows"] == 1 and
                   r["size"] == [560, 328] for r in windows)
    frames = {}
    for index, row in enumerate(actual):
        name = row["state"]
        ref = native[min(index, len(native)-1)]
        assert ref["active"] and ref["outline"] and ref["pitch"] == 24 and ref["scale"] == 1
        assert ("Dark" in ref["appearance"]) == dark and ref["rows"] == len(order(name))
        expected = 11 if name == "range" else ref["selection"]
        assert row["selection"] == expected and row["ids"] == order(name), (folder, name, "identity")
        assert row["column"] == ref["column"] and row["descending"] == ref["descending"], (name, "sort")
        widths = np.diff([10, *ref["columns"]]).tolist()
        assert np.allclose(row["widths"], widths, atol=.01, rtol=0), (name, row["widths"], widths)
        geometry = dict(ref, firstCenter=109) if name == "thumb-top" else ref
        selected = [11, 12] if name == "range" else [expected]
        shown, thumb = pixels(folder, name, geometry, scale, dark, selected)
        if name in STEPS:
            swift_rows, swift_thumb = pixels(reference, name, ref, 1, dark, selected)
            assert swift_rows == shown and np.max(np.abs(np.subtract(thumb, swift_thumb))) <= 2, (name, thumb, swift_thumb)
        else:
            assert thumb == frames["reset" if name == "thumb-top" else "back"]["thumb"], name
        if backend != "mac":
            accessibility(row, shown, selected, widths, scale, backend == "windows")
        frames[name] = dict(selection=expected, visible=shown, highlighted=[i for i in shown if i in selected],
                            widths=widths, thumb=thumb)
    return dict(backend=backend, scale=scale, appearance="dark" if dark else "light",
                swiftui_states=len(native), observations=len(actual), frames=frames)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--check-recorded", action="store_true")
    for platform in ("mac", "windows", "x11", "wayland"):
        source.add_argument("--" + platform, type=Path)
    parser.add_argument("--reference", type=Path, help="Override the SwiftUI capture root")
    args = parser.parse_args()
    reference = args.reference or args.mac or ROOT / "mac"
    for platform in ("mac", "windows", "x11", "wayland"):
        path = getattr(args, platform)
        if not path and not args.check_recorded:
            continue
        path = path or ROOT / platform
        for theme in ("light",) if platform == "x11" else ("light", "dark"):
            theme_dir = path if platform == "x11" else path / theme
            scales = {"x11": [1, 1.25, 1.5, 2], "wayland": [1, 2]}.get(platform, [1])
            for scale in scales:
                folder = theme_dir / str(scale) if len(scales) > 1 else theme_dir
                if platform == "mac":
                    folder /= "gpui"
                result = verify(folder, reference / theme / "swiftui", platform, theme == "dark", scale)
                file = folder / "results.json"
                if args.check_recorded:
                    assert json.loads(file.read_text()) == result, file
                else:
                    file.write_text(json.dumps(result, indent=2) + "\n")
                print(platform, theme, scale, result["observations"], "table states compared")
