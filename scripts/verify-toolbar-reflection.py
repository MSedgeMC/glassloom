"""Compare the grouped reflection with SwiftUI and the previous Metal shader."""
import argparse
import json
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory

import numpy as np
from PIL import Image

from toolbar_layers import replay_layers
from toolbar_motion import FACE, TRAVEL, reference, verify_toolbar

BASE = Path(__file__).resolve().parents[1] / "evidence/macos/metal-motion"
CURRENT = BASE / "reflection"
THEMES = ("light", "dark")


def read(path):
    with Image.open(path) as image:
        assert image.mode == "RGB", path
        return np.asarray(image)


def restore(folder, capture, archive):
    # Keep a lossless change from the previous archive for each readback.
    # Reconstruct the CI directory so both runs pass through the same graders.
    if capture:
        # Group optics should leave standalone buttons untouched. Check the
        # full set before discarding the redundant copies from the new run.
        for theme in THEMES:
            for scene in ("brick", "camera", "stripes"):
                path = Path(theme) / (scene + ".png")
                np.testing.assert_array_equal(read(BASE/path), read(capture/path), err_msg=str(path))
        for filename in ("environment.json", "layers.json", "toolbar.json", "shadow.json", "stripes.json"):
            shutil.copyfile(capture/filename, archive/filename)
    for filename in ("toolbar.json", "shadow.json"):
        shutil.copyfile(archive/filename, folder/filename)
    for theme in THEMES:
        (folder/theme).mkdir()
        if capture:
            (archive/theme).mkdir(exist_ok=True)
        for path in (BASE/theme).glob("*.webp"):
            old = read(path)
            delta = archive / theme / (path.stem + "-xor.webp")
            if capture:
                new = read(capture/theme/path.name)
                assert new.shape == old.shape
                Image.fromarray(old ^ new).save(delta, lossless=True)
            changes = read(delta)
            assert changes.shape == old.shape, delta
            pixels = old ^ changes
            if capture:
                np.testing.assert_array_equal(pixels, new)
            Image.fromarray(pixels).save(folder/theme/path.name, lossless=True, method=0)


def verify_layers(folder, results):
    actual = {theme: replay_layers(theme, folder=folder/theme) for theme in THEMES}
    assert actual == json.loads(results.read_text())
    return actual


def comparison(theme, scene, folder):
    steps, native = reference(scene, theme)
    positions = TRAVEL[steps]
    # SwiftUI occasionally missed a forward step. Take its first visible
    # presentation in either direction. Never synthesize missing pixels.
    assert set(positions) == set(range(65))
    matched = native[[np.flatnonzero(positions == n)[0] for n in range(65)]]
    old, new = [read(root/theme/(scene+".webp")).reshape(65, 128, 320, 3)
                for root in (BASE, folder)]
    np.testing.assert_array_equal(old[:, FACE], new[:, FACE])
    columns = [image[:, 8:120, 40:280] for image in (old, matched, new)]
    return np.concatenate(columns, axis=2).astype(np.uint8).reshape(-1, 720, 3)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, help="New Metal replay directory to compare and save")
    parser.add_argument("--write-strips", action="store_true", help="Rebuild the matching showcase crops")
    args = parser.parse_args()
    if args.archive and not args.write_strips:
        parser.error("--archive requires --write-strips to keep the viewer in sync")
    # Regrade the whole capture before replacing any of the published data.
    # Staging on the same filesystem also keeps readers from seeing a partial strip.
    with TemporaryDirectory(dir=BASE if args.write_strips else None) as tmp:
        folder = Path(tmp)
        staged = folder/"reflection"
        if args.write_strips:
            staged.mkdir()
        archive = staged if args.archive else CURRENT
        restore(folder, args.archive, archive)
        assert (json.loads((BASE/"layers-environment.json").read_text())["shader_sha256"]
                == json.loads((BASE/"environment.json").read_text())["shader_sha256"])
        before = verify_layers(BASE, BASE/"layers.json")
        after = verify_layers(folder, archive/"layers.json")
        verify_toolbar(folder, check_recorded=True, with_shadow=True)
        old, new = [json.loads((path/"toolbar.json").read_text()) for path in (BASE, archive)]
        for theme in THEMES:
            for scene in ("text", "photo"):
                for name in ("rim", "rim_change", "highlight", "highlight_change"):
                    assert new[theme][scene][name] < old[theme][scene][name], (theme, scene, name)
                pixels = comparison(theme, scene, folder)
                path = (staged if args.write_strips else CURRENT)/f"{theme}-{scene}.webp"
                if args.write_strips:
                    Image.fromarray(pixels).save(path, lossless=True)
                np.testing.assert_array_equal(read(path), pixels, err_msg=str(path))
            for key in ("crossing", "order_error", "overlap"):
                def average(run):
                    return np.mean([row["default"][key] for cases in run[theme].values() for row in cases.values()])
                first, last = average(before), average(after)
                print(f"{theme} {key}: {first:.3f} → {last:.3f}")
                # A changed rear rim is itself part of the second backdrop.
                if key == "overlap":
                    assert last <= first + .05
                else:
                    assert last < first
        if args.write_strips:
            for path in staged.rglob("*"):
                if path.is_file():
                    dest = CURRENT/path.relative_to(staged)
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    path.replace(dest)
    print("Verified 260 paired toolbar positions and 144 views per Metal shader across the layer study")


if __name__ == "__main__":
    main()
