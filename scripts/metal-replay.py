"""Replay Glassloom motion fixtures with the GPUI build's Metal shader and quad ABI."""
import argparse
import ctypes
from functools import partial
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

import numpy as np
from PIL import Image

from button_optics import LAST, verify
from glass_replay import button_scene, button_tile, lens_parameters, toolbar_tiles
from scroll_metrics import COMMANDS, registration

ROOT = Path(__file__).resolve().parents[1]


class Metal:
    def __init__(self, build, work):
        shader = (build / "stitched_shaders.metal").read_bytes()
        if not (shader.startswith((build / "scene.h").read_bytes()) and
                shader.endswith((ROOT / ".deps/gpui/src/platform/mac/shaders.metal").read_bytes())):
            raise ValueError("Stale shader or bindings. Rebuild glassloom-probe before replay.")
        self.digest = hashlib.sha256(shader).hexdigest()
        library = work / "metal-replay.dylib"
        subprocess.run(["xcrun", "clang", "-dynamiclib", "-fobjc-arc", "-O2", "-I", build,
                        "-framework", "Foundation", "-framework", "Metal",
                        ROOT / "reference/interaction/MetalReplay.m", "-o", library], check=True)
        self.api = ctypes.CDLL(str(library))
        self.api.prepare_replay.argtypes = [ctypes.c_char_p]
        self.api.prepare_replay.restype = ctypes.c_char_p
        self.api.render_replay.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p]
        name = self.api.prepare_replay(shader)
        if not name:
            raise RuntimeError("Unable to start the Metal glass pipeline")
        self.device = name.decode()

    def render(self, source, cy, strength, **settings):
        w, h = source.size
        assert source.mode == "RGBA" and max(w, h) >= 16
        bgra = bytearray(source.tobytes("raw", "BGRA"))
        pixels = (ctypes.c_uint8 * len(bgra)).from_buffer(bgra)
        lens = lens_parameters(w, cy, strength, **settings)
        if not self.api.render_replay(w, h, pixels, lens):
            raise RuntimeError("Metal readback failed")
        return np.frombuffer(bgra, np.uint8).reshape(h, w, 4)[:, :, 2::-1]


def capture(metal, output):
    for theme in ("light", "dark"):
        folder = output / theme
        folder.mkdir(parents=True, exist_ok=True)
        dark = theme == "dark"
        render = partial(metal.render, dark=dark)
        for scene, last in LAST.items():
            source = button_scene(scene)
            grid = Image.new("RGB", (2240, (last//10 + 1)*80))
            for i in range(last+1):
                tile = button_tile(render, source, i, dark)
                grid.paste(Image.fromarray(tile), (224*(i%10), 80*(i//10)))
            grid.save(folder / (scene + ".png"))
        for scene in ("text", "photo"):
            travel = np.r_[0, COMMANDS]
            frames = np.stack(list(toolbar_tiles(render, scene, theme, travel)))
            np.testing.assert_array_equal(registration(scene, theme)(frames), travel)
            np.testing.assert_array_equal(frames[:64], frames[:64:-1])
            Image.fromarray(frames[:65].reshape(-1, 320, 3)).save(folder / (scene + ".webp"), lossless=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path, help="GPUI OUT_DIR containing scene.h and stitched_shaders.metal")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        metal = Metal(args.build, Path(tmp))
        host = dict(device=metal.device, shader_sha256=metal.digest,
                    os=subprocess.check_output(["sw_vers", "-productVersion"], text=True).strip(),
                    revision=subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip())
        print(host, flush=True)
        args.output.mkdir(parents=True, exist_ok=True)
        (args.output / "environment.json").write_text(json.dumps(host, indent=2) + "\n")
        capture(metal, args.output)
        verify(args.output, check_recorded=False)


if __name__ == "__main__":
    main()
