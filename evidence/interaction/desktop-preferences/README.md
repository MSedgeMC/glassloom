# Linux desktop preferences during a drag

On 13 December 2026, 24 windows ran on Mesa 25.0.7 llvmpipe Vulkan with LLVM 19.1.7. The study covers X11 under Xvfb and Openbox, and Wayland under headless Sway. Both ran light and dark at 1× and 2×. Each window had an isolated D-Bus session with the GTK settings portal. No host preference changed.

Run `./scripts/compare-linux --preferences OUTPUT` with Docker. To regenerate these strips, run `python3 scripts/verify-desktop-preferences.py OUTPUT --output evidence/interaction/desktop-preferences`. To regrade the saved run, use `python3 scripts/verify-desktop-preferences.py evidence/interaction/desktop-preferences --check-recorded`.

The [results](results.json) keep independent RGB digests, the lab’s render sequence, control callbacks and AT-SPI states. Every pair produced identical crops across compositors. Each PNG stacks the crops in time order. The probe waits for the first nonblack buffer at startup, then takes one sample per state after a fixed settling interval. Sway uses the transparent capture cursor so a held pointer cannot cover the thumb. The slider crop excludes its per-frame counter.

## Material

The first lab render used the requested theme and high contrast in all eight launches. Rows show Clear, Regular, Frosted, edited Regular at high contrast, edited Regular at standard contrast, default Regular at standard contrast and restored high contrast. The edit sets saturation to zero and rim width to 0.75×. Only standard contrast should show this edit.

[Light 1×](light-1-material.png) · [Light 2×](light-2-material.png) · [Dark 1×](dark-1-material.png) · [Dark 2×](dark-2-material.png)

The verifier registers the [Metal](../../macos/contrast/metal/) and [SwiftUI](../../macos/contrast/increased/) tonal steps separately, averaging 2× reference pixels for the 1× comparison. The interior excludes the label and outer 2 pt. Both the interior and rim must stay below 4/255 mean absolute RGB error against Metal. The largest was 2.334. Against SwiftUI the largest interior error was 7.797 for dark Regular and the largest rim error was 15.984 for Clear. The native comparison still has visible differences.

## Controls

Each strip follows one drag. The first five rows show the held thumb, high contrast, the finish edit, standard contrast with that edit, then high contrast again. The next four show reduced motion, a reversal, the return and resumed motion. The last three show standard contrast with the edit, the original profile and release outside the control.

[Light switch](light-2-switch.png) · [Dark switch](dark-2-switch.png) · [Light slider](light-2-slider.png) · [Dark slider](dark-2-slider.png)

The switch kept its bound value off until release and emitted one change to on. Reduced motion replaced the lifted lens with a solid thumb. The slider kept its held shape and focus, with exactly three callbacks at 75, 30 and 75. Both restored the previous finish when high contrast ended. These are settled states on a software adapter. They do not measure hardware latency or establish a native macOS motion match.
