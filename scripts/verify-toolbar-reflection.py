"""Compare the grouped reflection with SwiftUI and the previous Metal shader."""
import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from PIL import Image

from toolbar_motion import FACE, TRAVEL, reference, verify_toolbar
from toolbar_archive import BASE, REFLECTION as CURRENT, THEMES, read, restore, verify_layers, publish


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
            publish(staged, CURRENT)
    print("Verified 260 paired toolbar positions and 144 views per Metal shader across the layer study")


if __name__ == "__main__":
    main()
