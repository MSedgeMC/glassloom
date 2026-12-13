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
from glass_replay import button_scene, button_tile, lens_parameters
from stripe_metrics import check_displacement
from toolbar_layers import capture as split_layers, pair, panel_at, replay_layers
from layer_travel import check_travel
from toolbar_motion import replay, shadow_delta, verify_toolbar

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
        self.api.prepare_replay.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_size_t]
        self.api.render_replay.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_int, ctypes.c_int]
        self.api.render_replay.restype = ctypes.c_double
        planner = work / "region.dylib"
        subprocess.run(["rustc", "--crate-type=cdylib", "--edition=2024", "-O",
                        ROOT / "reference/interaction/MetalRegion.rs", "-o", planner], check=True)
        self.planner = ctypes.CDLL(str(planner))
        self.planner.plan_region.argtypes = [ctypes.c_uint32, ctypes.c_uint32, ctypes.c_void_p, ctypes.c_void_p]
        self.planner.plan_region.restype = None
        name = ctypes.create_string_buffer(256)
        if not self.api.prepare_replay(shader, name, len(name)):
            raise RuntimeError("Unable to start the Metal glass pipeline")
        self.device = name.value.decode()

    def render(self, source, cy, strength, **settings):
        lens = lens_parameters(source.width, cy, strength, **settings)
        return self.draw(source, [lens], True)[0]

    def draw(self, source, lenses, cropped, *, labels=False):
        w, h = source.size
        assert source.mode == "RGBA" and max(w, h) >= 16
        bgra = bytearray(source.tobytes("raw", "BGRA"))
        pixels = (ctypes.c_uint8 * len(bgra)).from_buffer(bgra)
        commands = []
        copied = 0
        for lens in lenses:
            region = (ctypes.c_uint32 * 4)(0, 0, w, h)
            if cropped:
                self.planner.plan_region(w, h, lens, region)
            x, y, width, height = region
            assert 0 < x+width <= w and 0 < y+height <= h
            copied += width*height
            commands.append(lens + bytes(region))
        elapsed = self.api.render_replay(w, h, pixels, b"".join(commands), len(lenses), labels)
        if elapsed < 0:
            raise RuntimeError("Metal readback failed")
        return np.frombuffer(bgra, np.uint8).reshape(h, w, 4)[:, :, 2::-1], copied, elapsed


def travel(metal, theme, output):
    dark = theme == "dark"

    def draw(source, offset, gap, shadow):
        # Each view uses one command buffer. Draw the glyphs between backdrop
        # copies and the green registration mark after the last glass draw.
        panel = panel_at(source, offset)
        lenses = {side: lens_parameters(panel.width, dark=dark, **pair(side, gap, shadow))
                  for side in (-1, 1)}
        views = []
        for order in ((-1,), (1,), (-1, 1), (1, -1)):
            pixels, _, _ = metal.draw(panel, [lenses[i] for i in order], True, labels=True)
            views.append(pixels[316:484, 120:520])
        return np.stack(views)

    # On the return leg read back each isolated lens, then add its symbols
    # on the host. Test the live dependency against this independent path.
    split = partial(split_layers, partial(metal.render, dark=dark))
    return check_travel(theme, draw, split, output/theme)


def compare_regions(metal, output):
    # Repeat the same paint order, replacing only the snapshot rectangle.
    # Changing the texture size can round a linear sample differently.
    report = {}
    def run(label, source, lenses, repeats=1):
        times = {"full": [], "cropped": []}
        for trial in range(repeats):
            frames = {}
            for small in ([False, True] if trial % 2 == 0 else [True, False]):
                frame, pixels, elapsed = metal.draw(source, lenses, small)
                frames[small] = frame
                times["cropped" if small else "full"].append(round(elapsed, 4))
            if trial == 0:
                full = source.width * source.height * len(lenses)
                visible = (frames[False] != np.asarray(source)[:, :, :3]).any(-1)
                assert visible.sum() > 500, label
                error = np.abs(frames[True].astype(np.int16) - frames[False])
                stats = dict(lenses=len(lenses), full_pixels=full, copied_pixels=pixels,
                             max_error=int(error.max()), mean_error=round(float(error.sum() / (3*visible.sum())), 5))
                print(label, stats, flush=True)
                report[label] = stats
                assert stats["max_error"] <= 4 and stats["mean_error"] < .1, label
        if repeats > 1:
            # Leave the first pair out to warm the pipelines in both cases.
            report[label]["gpu_ms"] = {k: v[1:] for k, v in times.items()}

    with Image.open(ROOT/"reference/groups/coffee.png") as image:
        art = image.convert("RGBA")
    for w, h in [(1920, 1080), (3840, 2160)]:
        source = art.resize((w, h), Image.Resampling.BILINEAR)
        for count in (1, 8, 24):
            cols, rows = min(8, count), max(1, count//8)
            lenses = [lens_parameters(w, h/2 + (i//cols-(rows-1)/2)*168, .5,
                         cx=w/2 + (i%cols-(cols-1)/2)*112, dark=False,
                         scale=2, continuous=(48, 48, 24)) for i in range(count)]
            label = f"{w}x{h}-{count}"
            run(label, source, lenses, repeats=7)
            assert report[label]["copied_pixels"] < report[label]["full_pixels"] / 3
    for w, h in [(960, 720), (959, 720), (960, 719), (959, 719)]:
        source = art.resize((w, h))
        # Fractional centers, clipping, mixed strengths, overlap and shadow.
        lenses = [
            lens_parameters(w, 18.5, .35, cx=60, dark=False, scale=1.5, button=True),
            lens_parameters(w, 316.25, .5, cx=491.5, dark=True, scale=2, group=(2, 8, 32), group_shadow=1.),
            lens_parameters(w, 362.5, .5, cx=581, dark=False, scale=2, vertical=True,
                            group=(3, (10, 6), 32), diameters=(36, 60, 44)),
            lens_parameters(w, 420, 0., cx=490, dark=True, scale=2, switch=True),
            lens_parameters(w, h-12, 1., cx=w-76, dark=False, scale=1.5, inactive=True),
        ]
        run(f"mixed-{w}x{h}", source, lenses)
    (output/"regions.json").write_text(json.dumps(report, indent=2) + "\n")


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
            frames = replay(render, scene, theme)
            shaded = replay(render, scene, theme, group_shadow=1.)
            delta = shadow_delta(frames, shaded)
            for name, pixels in [(scene, frames), (scene+"-shadow", delta)]:
                Image.fromarray(pixels.reshape(-1, 320, 3)).save(folder / (name + ".webp"), lossless=True)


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
        layers, stripes = {}, {}
        for theme in ("light", "dark"):
            render = partial(metal.render, dark=theme == "dark")
            layers[theme] = replay_layers(theme, render, args.output/theme)
            stripes[theme] = check_displacement(render, theme)
        for name, scores in (("layers", layers), ("stripes", stripes)):
            (args.output/(name+".json")).write_text(json.dumps(scores, indent=2) + "\n")
        verify_toolbar(args.output, check_recorded=False, with_shadow=True)
        verify(args.output, check_recorded=False)
        compare_regions(metal, args.output)
        sweeps = {theme: travel(metal, theme, args.output) for theme in ("light", "dark")}
        (args.output/"travel.json").write_text(json.dumps(sweeps, indent=2) + "\n")


if __name__ == "__main__":
    main()
