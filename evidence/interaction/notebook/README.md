# Field Notes commands

[Example](../../../crates/glassloom/examples/notebook/scene.rs) · [Inputs](../../../ports/notebook.steps) · [Study](../../../docs/research.md#commands-in-field-notes) · [Windows recording](https://github.com/cloakyard/glassloom/actions/runs/49301141541)

The runtime comes from `5bd26478`. The same 46 states cover four menus, two independent fields, a configurable toolbar, an inspector and a sidebar. The app starts as a draft with an empty archive. Archive Copy has no handler until Pin Note is active. Mark Draft and Save Snapshot exercise insertion and replacement. Removing the toolbar button leaves Pin Note available from the menu and keyboard. The text fields share a private clipboard.

## What the recordings show

- [Linux](linux/results.json) has four light X11 runs at 1×, 1.25×, 1.5× and 2× and four Wayland runs in light and dark at 1× and 2×. Each uses software Vulkan. The AT-SPI trees include command order and availability, focus, field text and selections. A 1600-pixel X11 display clipped the initial 2× client. That case was repeated on a 1920-pixel display. The optional first-draw images are outside the 46 graded states.
- [Windows](windows/results.json) has light and dark runs at 96 DPI on Windows Server 2022. Each observation records one 800 × 460 client. These checks use the visible preview and window observations. Only Linux records the exact text selection and focused control.

The verifier samples fixed workspace colors and measures the colored preview's vertical extent. It compares independent regions for archive counts, toolbar changes, menu availability, snapshots and edited text. Changed area counts logical square points where a channel differs by more than 15 levels. Undo and Redo must restore the earlier preview. An unavailable shortcut must leave the archive unchanged.

Native menus, SwiftUI parity, system clipboard interoperability, multi-window routing, real GPU behavior and screen reader speech remain open. The toolbar example toggles one button within the session.

## Repeat the checks

Run `python3 scripts/verify-notebook.py` with NumPy and Pillow. For fresh runs, use `./scripts/compare-scroll-bars-linux --notebook` or the **Notebook command runtime** workflow. Pass an individual capture directory with `--linux PATH` or `--desktop PATH`. Keep both desktop themes together. Use `--write` only when replacing the archived results after inspecting new captures.
