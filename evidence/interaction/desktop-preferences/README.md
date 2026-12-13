# Linux glass during focus, contrast and motion changes

On 13 December 2026, 24 windows ran on Mesa 25.0.7 llvmpipe Vulkan with LLVM 19.1.7. The study covers X11 under Xvfb and Openbox, and Wayland under headless Sway. Both ran light and dark at 1× and 2×. Each window had an isolated D-Bus session with the GTK settings portal. No host preference changed.

Run `./scripts/compare-linux --preferences OUTPUT` with Docker. To regenerate these strips, run `python3 scripts/verify-desktop-preferences.py OUTPUT --output evidence/interaction/desktop-preferences`. To regrade the saved run, use `python3 scripts/verify-desktop-preferences.py evidence/interaction/desktop-preferences --check-recorded`.

The [results](results.json) keep independent RGB digests, the lab’s render sequence, control callbacks and AT-SPI states. Every pair produced identical crops across compositors. Each PNG stacks the crops in time order. The 24 windows contributed 408 samples, with 27 per material window and 12 per control window. The probe waits for the first nonblack buffer at startup, then takes one sample per state after a fixed settling interval. Sway uses the transparent capture cursor so a held pointer cannot cover the thumb. The slider crop excludes its per-frame counter.

## Material

[Light 1×](light-1-material.png) · [Light 2×](light-2-material.png) · [Dark 1×](dark-1-material.png) · [Dark 2×](dark-2-material.png)

The first lab render used the requested theme and high contrast in all eight launches. Each strip follows the same sequence.

| Rows | What to look for |
| --- | --- |
| 1–7 | Clear, Regular, Frosted, edited Regular at high and standard contrast, default Regular at standard contrast, then high contrast again. The edit sets saturation to zero and rim width to 0.75×. Only standard contrast shows this edit. |
| 8–19 | Clear, Frosted and Regular each lose focus to a second GTK window. The lab stays inactive while contrast changes from high to standard and back. The fourth row for each preset shows the return of focus. Inactive Clear keeps its diffuse appearance through the contrast change. |
| 20–27 | Bare steps, high contrast, edited high contrast, inactive high contrast, inactive standard contrast, active standard contrast with and without edits, then restored high contrast. |

Each group uses the same Regular surface and finish. The verifier samples eight members, five joins and six points beyond the contours. It compares the pair, uneven horizontal trio and vertical trio separately. This catches lost bridges, paint outside the outlines and missed changes in one group. We still need native high-contrast group captures to quantify the optical match.

### Comparison with SwiftUI

The verifier registers the [SwiftUI](../../macos/contrast/increased/) and [earlier Metal](../../macos/contrast/metal/) tonal steps separately, averaging the 2× references for the 1× comparison. The interior excludes the label and outer 2 pt. These are the largest active mean absolute RGB errors against SwiftUI across both scales, in levels out of 255. The [baseline](baseline/) contains the original seven-row strips from [c784d1e2](https://github.com/cloakyard/glassloom/commit/c784d1e294e34ada3911aeda9611d1aaadbacd64).

| High-contrast region | Before | After |
| --- | ---: | ---: |
| Clear rim, either theme | 15.984 | 8.089 |
| Dark Regular interior | 7.797 | 1.275 |
| Dark Regular rim | 9.356 | 6.294 |
| Light Regular rim | 11.940 | 11.940 |

Clear’s interior error stayed the same. Standard Regular, edited standard Regular and high-contrast Frosted matched their baseline pixels exactly. Light Regular’s rim now has the largest error in the active comparison.

For inactive tonal steps we only have the [native contact sheets](../../macos/contrast/metal/focus/). We resize a 260 × 92 pt region to 232 × 82 pixels with Lanczos, as in the reference sheets. We compare the interior outside the label and the outer 3 pt separately. Dark Regular’s interior error was 0.899 at 1× and 0.938 at 2×. Dark Clear’s rim had the largest error at 12.643. Keep these values separate from the full-resolution active comparison. The [offscreen check](../../../scripts/check_wgsl.py) also uses a full-resolution inactive color chart.

## Controls

Each strip follows one drag. The first five rows show the held thumb, high contrast, the finish edit, standard contrast with that edit, then high contrast again. The next four show reduced motion, a reversal, the return and resumed motion. The last three show standard contrast with the edit, the original profile and release outside the control.

[Light switch](light-2-switch.png) · [Dark switch](dark-2-switch.png) · [Light slider](light-2-slider.png) · [Dark slider](dark-2-slider.png)

The switch kept its bound value off until release and emitted one change to on. Reduced motion replaced the lifted lens with a solid thumb. The slider kept its held shape and focus, with exactly three callbacks at 75, 30 and 75. Both restored the previous finish when high contrast ended. These are settled states on a software adapter. They do not measure hardware latency or establish a native macOS motion match.
