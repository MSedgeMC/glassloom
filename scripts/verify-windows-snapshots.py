"""Compare the WARP backdrop schedule to Metal and grade full-window readback errors."""
import argparse
import json
from pathlib import Path
from statistics import median

EVIDENCE = Path(__file__).resolve().parents[1] / "evidence"


def verify(path):
    rows = json.loads(path.read_text())
    metal = json.loads((EVIDENCE / "macos/metal-motion/batches/live/batches.json").read_text())
    grids = {f"{size}-{count}" for size in ("960x540", "1920x1080", "3840x2160")
             for count in (1, 8, 24)}
    stacks = {f"{size}-{order}" for size in ("960x720", "959x719")
              for order in ("forward", "reverse")}
    assert set(rows) == grids | stacks, set(rows) ^ (grids | stacks)
    for key, row in rows.items():
        size, scene = key.split("-")
        w, h = map(int, size.split("x"))
        count = 4 if key in stacks else int(scene)
        full = w * h * count
        assert row["lenses"] == count and row["full_pixels"] == full, key
        assert 0 <= row["max_error"] <= 4 and 0 <= row["mean_error"] < .1, key
        area = row["copied_pixels"]
        if key in stacks:
            # Every draw depends on previous paint. Odd dimensions prevent
            # cropping on either axis without shifting the mip samples.
            assert row["copies"] == 4, key
            if w % 16:
                assert area == full and row["max_error"] == row["mean_error"] == 0, key
            else:
                assert 0 < area < full, key
            continue
        ref = metal[key]
        assert row["copies"] == ref["passes"] and area == ref["copied_pixels"], key
        assert 0 < area < full / 5, key
        # WARP wall time includes transfer costs. Only report the medians.
        times = []
        for source in ("full_us", "planned_us"):
            samples = row[source]
            assert len(samples) == 6 and all(t > 0 for t in samples), (key, source)
            times.append(median(samples) / 1000)
        print(f'{key}: {row["copies"]} copies, {area:,}/{full:,} pixels, '
              f'WARP {times[0]:.2f} → {times[1]:.2f} ms')
    print("All 9 WARP grids match Metal. Both paint orders passed at both fractional-scale sizes.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("snapshots", type=Path, nargs="?",
                        default=EVIDENCE / "windows/warp/regions/snapshots.json")
    verify(parser.parse_args().snapshots)
