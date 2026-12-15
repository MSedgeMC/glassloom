import {createGlassRenderer} from "../../ports/web/glass.mjs";
import shader from "../../shaders/glass.wgsl?raw";

// Keep the original backdrop separate. A second draw must never refract the previous frame.
function coast(canvas: HTMLCanvasElement, dark: boolean, shifted: boolean) {
  const ctx = canvas.getContext("2d")!;
  ctx.save();
  ctx.scale(canvas.width / 720, canvas.height / 540);
  const sky = ctx.createLinearGradient(0, 0, 0, 540);
  const stops = dark ? ["#101831", "#58548d", "#eb9389", "#455998", "#092038"]
    : ["#639fe0", "#b1dcef", "#ffe1b8", "#8ac8d8", "#1a7491"];
  stops.forEach((color, i) => sky.addColorStop(i / 4, color));
  ctx.fillStyle = sky;
  ctx.fillRect(0, 0, 720, 540);
  ctx.translate(shifted ? -128 : 0, 0);
  ctx.beginPath();
  ctx.ellipse(635, 100, 38, 38 * canvas.width / canvas.height * 0.75, 0, 0, 2 * Math.PI);
  ctx.fillStyle = "#fff8d9";
  ctx.fill();
  const paths = [
    "M0 172 Q120 225 190 170 T450 174 T705 188 L870 107 V300 H0Z",
    "M0 115 Q70 164 105 213 T305 270 L480 283 H0Z",
    "M870 144 Q720 156 657 262 L448 302 L870 318Z",
    "M0 325 Q146 319 207 402 T600 540 H0Z",
    "M870 340 Q680 349 630 431 T240 540 H870Z",
  ];
  const ink = dark ? ["#57557c","#30376a","#25395d","#142746","#0d1c37"]
    : ["#8eafc5","#567faf","#44869e","#255777","#153960"];
  for (const [i, shape] of paths.entries()) {
    ctx.fillStyle = ink[i];
    ctx.fill(new Path2D(shape));
  }
  ctx.restore();
}

export function mountScene(trial: HTMLElement) {
  const art = trial.querySelector<HTMLCanvasElement>("#art")!;
  const canvas = trial.querySelector<HTMLCanvasElement>("#lens")!;
  const form = trial.querySelector("form")!;
  const strength = trial.querySelector<HTMLInputElement>("#strength")!;
  const opaque = trial.querySelector<HTMLInputElement>("#opaque")!;
  const shift = trial.querySelector<HTMLInputElement>("#shift")!;
  const status = trial.querySelector<HTMLElement>("#render-status")!;
  const level = trial.querySelector<HTMLOutputElement>("#level")!;
  const reduced = matchMedia("(prefers-reduced-transparency: reduce), (forced-colors: active)");
  const contrast = matchMedia("(prefers-contrast: more)");
  const dark = matchMedia("(prefers-color-scheme: dark)");
  let renderer: Awaited<ReturnType<typeof createGlassRenderer>> = null;
  let pending = false, unavailable = false, frame = 0, paused = false;

  // Allow one replacement per page. A failing adapter must never start a retry loop.
  let attemptedRecovery = false;
  function fallback(error: unknown, reason?: string) {
    console.warn("Glassloom switched to an opaque surface", error);
    const recover = reason === "device-lost" && renderer !== null && !attemptedRecovery;
    if (recover) attemptedRecovery = true;
    renderer?.destroy();
    renderer = null;
    canvas.hidden = true;
    unavailable = !recover;
    schedule();
  }
  async function prepare() {
    pending = true;
    try {
      const next = await createGlassRenderer(canvas, shader, fallback);
      if (paused) next?.destroy();
      else if (next) renderer = next;
      else unavailable = true;
    } catch (error) { fallback(error); }
    finally { pending = false; schedule(); }
  }
  function schedule() {
    if (!frame && !paused) frame = requestAnimationFrame(paint);
  }
  function paint() {
    frame = 0;
    const area = art.getBoundingClientRect();
    if (!area.width || !area.height) return;
    const box = form.getBoundingClientRect();
    const scale = Math.min(devicePixelRatio, 3);
    const w = Math.round(area.width * scale), h = Math.round(area.height * scale);
    if (art.width !== w || art.height !== h) { art.width = w; art.height = h; }
    coast(art, dark.matches, shift.checked);
    const solid = opaque.checked || reduced.matches;
    if (!solid && !renderer && !unavailable && !pending) void prepare();
    if (!solid && renderer) {
      try {
        renderer.draw(art, {x: box.left - area.left, y: box.top - area.top, width: box.width,
          height: box.height, radius: 24, continuous: true, scale, dark: dark.matches,
          contrast: contrast.matches, strength: strength.valueAsNumber / 100});
      } catch (error) { fallback(error); }
    }
    canvas.hidden = solid || !renderer;
    opaque.disabled = reduced.matches || unavailable;
    strength.disabled = canvas.hidden;
    const mode = solid ? "Opaque" : unavailable ? "Opaque · WebGPU unavailable"
      : renderer ? "WebGPU · Shared glass shader" : "Checking WebGPU…";
    if (status.textContent !== mode) status.textContent = mode;
    const presets: Record<string, string> = {"0": "Clear", "50": "Regular", "100": "Frosted"};
    level.value = canvas.hidden ? "Off" : presets[strength.value] ?? strength.value + "%";
  }
  const observer = new ResizeObserver(schedule);
  observer.observe(art);
  observer.observe(form);
  for (const control of [strength, opaque, shift]) control.addEventListener("input", schedule);
  for (const pref of [dark, contrast, reduced]) pref.addEventListener("change", schedule);
  window.addEventListener("resize", schedule);
  window.addEventListener("pagehide", () => {
    paused = true;
    cancelAnimationFrame(frame);
    frame = 0;
    renderer?.destroy();
    renderer = null;
  });
  window.addEventListener("pageshow", () => { paused = false; schedule(); });
  schedule();
}
