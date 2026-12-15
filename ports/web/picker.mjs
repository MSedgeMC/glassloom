// Controlled selection. The host supplies the committed index and availability on each update.
export function mountPicker(group, onChange) {
  const choices = Array.from(group.querySelectorAll('button[role="radio"]'));
  const controller = new AbortController();
  const options = {signal: controller.signal};
  let selected = -1;
  let preview = null;
  let drag = null;
  const active = () => choices.indexOf(document.activeElement);
  const available = i => !!choices[i] && !choices[i].disabled;
  function cursor() {
    if (available(preview)) return preview;
    return available(selected) ? selected : choices.findIndex(choice => !choice.disabled);
  }
  function paint(focus = false) {
    const position = cursor();
    choices.forEach((button, i) => {
      button.tabIndex = i === position ? 0 : -1;
      button.setAttribute("aria-checked", String(i === selected));
      button.toggleAttribute("data-pressed", i === drag?.over);
    });
    if (focus) choices[position]?.focus();
  }
  function cancel() {
    const held = drag;
    drag = null;
    preview = null;
    if (held && group.hasPointerCapture(held.id)) group.releasePointerCapture(held.id);
  }
  function select(i) {
    cancel();
    if (available(i) && i !== selected) onChange(i);
    paint(true);
  }
  function hit(e) {
    const i = choices.indexOf(document.elementFromPoint(e.clientX, e.clientY)?.closest("button"));
    return available(i) ? i : -1;
  }
  group.addEventListener("keydown", e => {
    if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    const current = cursor();
    if (current < 0) return;
    if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
      const rtl = getComputedStyle(group).direction === "rtl";
      const step = (e.key === "ArrowRight") !== rtl ? 1 : -1;
      cancel();
      let i = current;
      do { i = (i + choices.length + step) % choices.length; } while (!available(i));
      preview = i;
      paint(true);
    } else if (e.key === " " || e.key === "Enter") {
      if (!e.repeat) select(current);
    } else if (e.key === "Escape" && (drag || preview !== null)) {
      cancel();
      paint(true);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }, options);

  group.addEventListener("pointerdown", e => {
    if (e.button !== 0 || !e.isPrimary || drag) return;
    e.preventDefault();
    const origin = hit(e);
    if (origin < 0) return;
    group.setPointerCapture(e.pointerId);
    drag = {origin, over: origin, id: e.pointerId};
    preview = null;
    paint(true);
  }, options);
  group.addEventListener("pointermove", e => {
    if (drag?.id !== e.pointerId) return;
    const over = hit(e);
    if (over === drag.over) return;
    drag.over = over;
    paint();
  }, options);
  group.addEventListener("pointerup", e => {
    if (drag?.id === e.pointerId) select(hit(e));
  }, options);
  function reset() {
    cancel();
    paint();
  }
  for (const type of ["lostpointercapture", "pointercancel"]) {
    group.addEventListener(type, e => { if (drag?.id === e.pointerId) reset(); }, options);
  }
  // Assistive activation has no pointer sequence. A pointer-generated click
  // following a cancelled press must never commit a second time.
  group.addEventListener("click", e => {
    const i = choices.indexOf(e.target.closest("button"));
    if (!e.detail && available(i)) select(i);
  }, options);
  group.addEventListener("focusout", e => {
    if (!group.contains(e.relatedTarget)) reset();
  }, options);
  window.addEventListener("blur", reset, options);
  return {
    update(value, unavailable = []) {
      const focused = active() >= 0;
      const blocked = new Set(unavailable);
      if (value !== selected || blocked.has(preview) ||
          (drag && (blocked.has(drag.origin) || blocked.has(drag.over)))) cancel();
      selected = value;
      choices.forEach((button, i) => { button.disabled = blocked.has(i); });
      group.setAttribute("aria-disabled", String(cursor() < 0));
      paint(focused);
    },
    focus() { paint(true); },
    destroy() { reset(); controller.abort(); },
  };
}
