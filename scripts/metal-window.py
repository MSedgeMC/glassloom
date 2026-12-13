"""Check actual GPUI backdrop traffic, independent of the physical frame-time gate."""
import argparse
import json
from pathlib import Path
import subprocess

from frame_study import p95


def summarize(trace):
    assert trace["key"] and all(active for _, _, active in trace["updates"]), "Window lost focus"
    assert not trace["reduce_transparency"] and not trace["increase_contrast"]
    assert [i for i, _, _ in trace["updates"]] == list(range(1, 145))
    rows = [r for r in trace["drawables"] if -r["x"] / trace["scale"] > 24]
    # Inspect all submitted scenes after warmup, including repeat draws.
    assert rows and -rows[-1]["x"] == 144 * trace["scale"], "Missing last scene"
    assert all(r["completed"] for r in rows)
    shapes = {(r["width"], r["height"], r["lenses"], r["copies"], r["copied_pixels"]) for r in rows}
    assert len(shapes) == 1, shapes
    w, h, lenses, copies, pixels = shapes.pop()
    return dict(width=w, height=h, scale=trace["scale"], submissions=len(rows),
                idle=sum(r["encoded"] >= trace["end"] - 1000 for r in rows),
                lenses=lenses, copies=copies, copied_pixels=pixels,
                gpu_p95_ms=p95([r["gpu_ms"] for r in rows]))


def verify(root, binary):
    report = {}
    for mode in ("opaque", "independent", "shared"):
        path = root / f"window-{mode}.json"
        if binary:
            subprocess.run([binary, "--frame-study", path.resolve(), "1920", "24", mode, "60"],
                           check=True, timeout=45)
        trace = json.loads(path.read_text())
        report[mode] = summarize(trace)
        print(mode, report[mode], flush=True)
    assert len({(r["width"], r["height"], r["scale"]) for r in report.values()}) == 1
    assert all(r["idle"] == 0 for r in report.values())
    opaque, separate, shared = report.values()
    assert opaque["lenses"] == opaque["copies"] == opaque["copied_pixels"] == 0
    assert shared["lenses"] == 3 and 0 < shared["copies"] <= 3 and shared["copied_pixels"] > 0
    assert separate["lenses"] == 24 and separate["copies"] == 8
    model = json.loads((root / "batches.json").read_text())
    grid = model[f'{separate["width"]}x{separate["height"]}-24']
    assert separate["copied_pixels"] == grid["copied_pixels"]
    dest = root / "window.json"
    if binary:
        dest.write_text(json.dumps(report, indent=2) + "\n")
    else:
        assert json.loads(dest.read_text()) == report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--capture", type=Path, metavar="BINARY")
    args = parser.parse_args()
    verify(args.root, args.capture)
