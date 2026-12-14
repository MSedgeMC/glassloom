"""Shared desktop capture readers and SwiftUI TextEditor comparison."""
import argparse
import io
import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageCms

ROOT = Path(__file__).resolve().parents[1]


def step_list(study):
    path = ROOT / "ports" / f"{study}.steps"
    return [line.split(":")[0] for line in path.read_text(encoding="utf-8").splitlines()]


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def rgb(path):
    with Image.open(path) as image:
        out = image.convert("RGB")
        if "icc_profile" in image.info:
            profile = ImageCms.getOpenProfile(io.BytesIO(image.info["icc_profile"]))
            out = ImageCms.profileToProfile(out, profile, ImageCms.createProfile("sRGB"))
        return np.asarray(out)


def changes_at(steps, step, *changes):
    """Look up the most recent expected change, independently of the app."""
    for start, value in reversed(changes):
        if steps.index(step) >= steps.index(start):
            return value
    raise ValueError(step)


NOTE = (ROOT / "crates/glassloom/examples/quill/note.txt").read_text(encoding="utf-8")
NATIVE = ("start", "title", "lineend", "newline", "typex", "typexy", "two", "cut")


def read_rows(folder, host, steps):
    conditions = {}
    if host == "mac":
        conditions = load(folder/"conditions.json")
        rows = [dict(state=k, title=title, windows=int(count), window=wid) for k, title, count, wid in
                (line.split("\t") for line in (folder/"windows.tsv").read_text(encoding="utf-8").splitlines())]
    else:
        data = load(folder/"observations.json")
        rows = data["states"] if host == "windows" else data
    assert [r["state"] for r in rows] == steps
    assert len({r["window"] for r in rows}) == 1
    return rows, conditions


def title_bounds(start, selected, scale=1):
    """Bounds of the first-line change, including the removed caret."""
    box = np.s_[:32*scale, :152*scale]
    y, x = np.where(abs(start[box].astype(np.int16)-selected[box]).max(2) > 15)
    assert x.size > 400 * scale**2
    values = [int(x.min()), int(y.min()), int(np.ptp(x)+1), int(np.ptp(y)+1)]
    return values if scale == 1 else [i/scale for i in values]


def compare_swiftui(folder, selections, expected, origin):
    native = folder / "swiftui"
    meta = load(native / "conditions.json")
    conditions = load(folder / "conditions.json")
    assert set(meta["states"]) == set(NATIVE)
    report = {}
    for step in NATIVE:
        info = meta["states"][step]
        assert info["selection"] == selections[step] and info["text"] == expected(step), step
        for key in ("os", "appearance", "scale", "keyWindow", "reduceTransparency", "increaseContrast", "reduceMotion"):
            assert conditions[step + ".png"][key] == meta[key], (step, key)
        ref = rgb(native / (step + ".png"))
        assert ref.shape == (216, 592, 3)
        assert (ref.max(2) < 150).sum() > 500
        report[step] = dict(selectionUTF16=info["selection"], paragraphs=info["text"].count("\n")+1)

    report["title"]["swiftuiBoundsPt"] = title_bounds(*(rgb(native/(s+".png")) for s in ("start", "title")))
    x, y = origin
    report["title"]["glassloomBoundsPt"] = title_bounds(*(rgb(folder/(s+".png"))[y:y+216, x:x+592] for s in ("start", "title")))
    return report


def run(archive, verify):
    parser = argparse.ArgumentParser(description=f"Grade the {archive.name} recordings.")
    args = parser.add_mutually_exclusive_group()
    args.add_argument("--linux", type=Path)
    args.add_argument("--desktop", type=Path)
    args.add_argument("--write", action="store_true")
    opt = parser.parse_args()
    if opt.linux:
        verify(opt.linux, "linux")
    elif opt.desktop:
        verify(opt.desktop, "mac" if (opt.desktop/"conditions.json").exists() else "windows")
    else:
        for name in ("linux", "windows", "mac"):
            folder = archive / name
            data = verify(folder, name)
            summary = folder / "results.json"
            if opt.write:
                summary.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
            else:
                assert data == load(summary), name
