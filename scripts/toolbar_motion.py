"""Match both legs of a group replay against the visible SwiftUI backdrop."""
from io import BytesIO
import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageCms

from glass_replay import toolbar_tiles
from scroll_metrics import COMMANDS, Recording, registration

CONTENT = Path(__file__).resolve().parents[1] / "evidence/interaction/content"
TRAVEL = np.r_[0, COMMANDS]
Y, X = np.ogrid[-63.5:64, -159.5:160]
RADIUS = np.hypot(abs(X)-52, Y)
# Outer arcs avoid the bridge. Omit the symbols at the two centers.
FACE = (RADIUS < 40) & (RADIUS > 12)
RIM = (RADIUS >= 40) & (RADIUS < 46) & (abs(X) > 52)
MASKS = {
    "face": FACE, "rim": RIM,
    "highlight": RIM & (Y < -24) & (RADIUS < 44),
    "shadow": (RADIUS >= 46) & (RADIUS < 64) & (abs(X) > 52) & (Y > 32),
}


def reference(scene, theme):
    record = Recording(CONTENT/scene/theme/"swiftui", theme, registration(scene, theme))
    steps = np.r_[0, record.steps]
    # ScreenCaptureKit supplied display RGB. The companion still retains its profile.
    with Image.open(CONTENT/"layers"/(theme+".png")) as still:
        display = ImageCms.ImageCmsProfile(BytesIO(still.info["icc_profile"]))
    frames = record.images[np.r_[0, record.presented]]
    strip = Image.fromarray(frames.reshape(-1, 320, 3))
    rgb = ImageCms.profileToProfile(strip, display, ImageCms.createProfile("sRGB"))
    return steps, np.array(rgb, dtype=np.int16).reshape(frames.shape)


def replay(render, scene, theme, **profile):
    frames = np.stack(list(toolbar_tiles(render, scene, theme, TRAVEL, **profile)))
    np.testing.assert_array_equal(frames[:64], frames[:64:-1])
    return frames[:65]


def mae(delta):
    return round(float(np.abs(delta).mean()), 3)


def measure(frames, scene, theme):
    assert frames.shape == (65, 128, 320, 3)
    np.testing.assert_array_equal(registration(scene, theme)(frames[TRAVEL]), TRAVEL)
    steps, native = reference(scene, theme)
    adjacent = np.diff(steps) == 1
    rendered = frames[TRAVEL[steps]]
    diff = rendered - native
    assert mae(diff[:, :, :32]) < 2, (scene, theme, "backdrop")
    result = dict(steps=len(steps)-1, adjacent=int(adjacent.sum()))
    assert result["adjacent"] >= 115
    for name, mask in MASKS.items():
        delta = diff[:, mask]
        result[name] = mae(delta)
        result[name + "_change"] = mae(np.diff(delta, axis=0)[adjacent])
    # If the renderer held the last frame, how much worse would the face look?
    result["previous"] = mae((rendered[:-1, FACE] - native[1:, FACE])[adjacent])
    print(theme, scene, result)
    assert result["face"] < result["previous"]
    assert result["face"] < (12 if scene == "photo" else 6) and result["rim"] < 14
    return result


def verify_toolbar(folder, check_recorded):
    scores = {}
    for theme in ("light", "dark"):
        scores[theme] = {}
        for scene in ("text", "photo"):
            with Image.open(folder/theme/(scene+".webp")) as image:
                assert image.mode == "RGB" and image.size == (320, 65*128)
                scores[theme][scene] = measure(np.asarray(image).reshape(65, 128, 320, 3), scene, theme)
    path = folder/"toolbar.json"
    if check_recorded:
        assert json.loads(path.read_text()) == scores
    else:
        path.write_text(json.dumps(scores, indent=2) + "\n")
