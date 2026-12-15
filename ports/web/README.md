# Glassloom in a browser

This experimental JavaScript port shares [glass.wgsl](../../shaders/glass.wgsl) with the desktop renderer. The [live example](../../site/src/pages/showcase/web.astro) is served at `/showcase/web/`. It has no runtime package dependencies. Use a secure context such as HTTPS or localhost. The released GPUI crate targets desktop applications.

## Draw a surface

Place a WebGPU output canvas between the backdrop and the HTML controls. Keep the controls on an opaque background until the first draw succeeds. Supply an origin-clean, opaque canvas or ImageBitmap. The renderer cannot sample arbitrary elements behind a page.

```js
import {createGlassRenderer} from "./ports/web/glass.mjs";
import shader from "./shaders/glass.wgsl?raw"; // Vite

const fallback = () => { output.hidden = true; };
let renderer;
try {
  renderer = await createGlassRenderer(output, shader, fallback);
  if (renderer) {
    renderer.draw(backdrop, {
      x: 24, y: 32, width: 248, height: 76, radius: 38,
      scale: backdrop.width / backdrop.clientWidth,
      strength: 0.5, dark: false, contrast: false
    });
    output.hidden = false;
  } else fallback();
} catch {
  fallback();
}
// On unmount, call renderer?.destroy().
```

Use the same CSS dimensions for both canvases. Positions and lengths are in CSS pixels relative to the source. Strength runs from Clear at 0 through Regular at 0.5 to Frosted at 1. The single active lens supports circular or continuous corners, bend, brightness, rim, highlight, halo and saturation. The renderer builds up to four smaller texture levels on the GPU and reuses them until the backdrop dimensions change. Draw again after changing the source, size or material.

The [example host](../../site/src/web-scene.ts) coalesces changes into animation frames. It preserves native controls and switches to an opaque panel on device loss, forced colors or reduced transparency. When an active device fails, the renderer releases its resources and calls the error handler with `"device-lost"` as the second argument. The host attempts one replacement per page. A second loss or failed setup leaves the form opaque.

The [Chromium recovery check](../../site/scripts/test-web.mjs) destroys the first SwiftShader device and holds the replacement while a keyboard edit changes the volume. The edit and focus survive the next draw. The next six idle animation frames submit no GPU work. After the second loss, the same slider accepts another edit on the opaque panel. This exercises explicit device destruction. Physical adapter resets and driver failures remain open.

## Navigate Settings

[The picker](picker.mjs) uses one tab stop. Its owner provides the selected index, updates disabled indices and accepts selection changes. Arrows preview, Space commits and Escape cancels. The host keeps a disabled selection visible. [Preferences](preferences.mjs) coordinates the switch, number input, sound picker and volume range. Tab can leave the form.

The [42-step recording](../../evidence/web/preferences.json) compares values and availability with [macOS AX](../../evidence/interaction/preferences-availability/mac/observations.json). Three desktop shortcuts focus the corresponding browser controls directly. Four window-wrap steps first check that Tab exits the form, then the test focuses the opposite endpoint. Browser focus at page load is outside the form. The test also changes the switch, repeat count and volume. Chromium used WebGPU. Firefox and WebKit exercised the forced opaque fallback. The replay checks DOM state and role queries. It does not measure speech or physical input.

## Reproduce

Use the site's pinned Node tools and Playwright browsers. Run these commands from the repository root with NumPy and Pillow available.

```sh
python3 scripts/verify-web-glass.py
python3 scripts/verify-web-glass.py --capture
cd site
npm run verify
npm run preview -- --host 127.0.0.1 --port 4321
```

In a second terminal inside `site`, run `SITE_URL=http://127.0.0.1:4321 npm run test:web -- --webgpu`. Omit `--webgpu` to force the opaque fallback on all three engines. Only the isolated Chromium comparison uses test flags to request software WebGPU. The published page uses normal feature detection. To refresh evidence after a deliberate review, add `--write` to the capture and WebGPU test commands.

## What the measurements show

The [24 browser crops](../../evidence/web/glass/results.json) cover two appearances, standard and increased contrast, three backdrops, and Clear and Regular at 2×. The grader locates the native capsule independently and excludes the foreground label from the interior mask. It measures the outer two points separately. The largest mean absolute RGB difference from SwiftUI was 5.402/255 inside the lens and 16.202/255 at the rim.

The 12 standard frames stayed below the 4/255 Metal interior limit. For increased contrast, only the corrected Metal tonal steps are archived. Dark Regular differed from those older Metal steps by 7.600/255 and from SwiftUI by 0.985/255. The [later WGSL contrast fit](../../docs/research.md#linux-desktop-contrast) targets SwiftUI. The report keeps the Metal mismatch visible. SwiftShader is a software adapter. Hardware performance and recovery, moving content, additional shapes, screen readers and Rust/Wasm integration remain open.
