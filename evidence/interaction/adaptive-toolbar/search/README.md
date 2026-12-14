# Editing search through toolbar overflow

Select the final two letters in `lake`, shrink the toolbar and widen it again. Typing `g` tells us whether the original selection survived.

| Observation | SwiftUI navigation item | Glassloom content toolbar |
| --- | --- | --- |
| 520 pt | [Field editor selects ke](swiftui/middle.png) | [Selection retained](mac/light/search/middle.png) |
| 360 pt | [Field removed](swiftui/compact.png) | [Editor and More](mac/light/search/compact.png) |
| 240 pt | [Only the title and overflow remain beside the window controls](swiftui/narrow.png) | [172 pt field](mac/light/search/narrow.png) |
| Back to 640 pt | [Query restored without an active editor](swiftui/restored.png) | [Selection retained](mac/light/search/restored.png) |
| Type g | [lake](swiftui/replace.png) | [lag](mac/light/search/replace.png) |

The [SwiftUI fixture](../../../../reference/interaction/AdaptiveToolbar.swift) clicks a custom navigation TextField once. It resizes the window programmatically with Keyboard Navigation enabled. The [binding](swiftui/search.json) retained the text when AppKit removed the field. SwiftUI’s focus binding stayed false even during editing. The checker uses the actual first responder, editor text and selected range. A range of `[2, 2]` represents location 2 and length 2 in UTF-16. The absent editor is recorded as `[-1, -1]`.

The [Glassloom example](../../../../crates/glassloom/examples/adaptive_toolbar/scene.rs) gives initial focus to a retained search entity and resizes a pane inside a fixed 640 × 240 pt client area. Keeping the editor available while commands move to More is a deliberate difference. The two examples use different placements. These recordings do not establish titlebar geometry, live window dragging, composition or screen reader parity.

## Search across three desktops

The [49 shared steps](../../../../ports/toolbar_search.steps) run in 12 configurations, giving 588 observations. macOS and Windows each use light and dark at 1×. X11 runs at 1×, 1.25×, 1.5× and 2×. Wayland uses light and dark at 1× and 2×.

- Compare [AppKit accessibility and NSTextInputClient](mac/light/search/tree.json), [UI Automation](windows/light/search/tree.json) and [AT-SPI](linux/x11/1/tree.json). The checks follow the selected text, focused control, scope and highlighted completion. Windows exposes only the menu subtree while the modal menu is open. The checker reads the field before and after dismissal.
- Pixel checks cover selection paint, both sides of the focus ring and the highlighted row. The [64 pt editor](linux/wayland/light/1/tiny.png) hides its magnifier and clear control. The [last completion](linux/x11/1/eighth.png) scrolls into view. Its natural center at 263 pt would be below the window.
- Tab reaches More, then Shift-Tab returns to the field after the menu closes. Tab reaches Previous in the wide layout. Dismissing the menu fires no command.
- Ctrl+Page Down switches from All to Water with the query `l` intact. Up selects the last of two matches. Ctrl+Page Up restores eight matches and Up now reaches Lyon. The replay checks both wrap directions.
- Keyboard input submits Lagoon and Lyon. A click submits Lake under Water. Accessibility actions activate All and then Lake without moving the pointer. The [callback log](windows/light/search/app.log) must contain exactly four submissions in that order.

## Composition during window resizing

These probes resize the actual window from 640 to 240 and 180 pt and back. They compare the platform coordinates with pixels from the underline while the text is still marked. The preedit includes an emoji and Japanese text. Both platforms convert and commit text, then exercise undo and redo.

- On macOS the [first rectangle](composition/before/mac/tree.json) began at −129.4 pt in the narrowest window. The [corrected rectangle](composition/mac/light/composition/tree.json) starts at 46 pt, aligned with the [visible underline](composition/mac/light/composition/narrow.png). The probe calls NSTextInputClient and cross-checks the value and selection with Accessibility. Writing `🌊Lake` and selecting UTF-16 offsets 2 through 6 via Accessibility lets a typed `g` replace just `Lake`. There are 15 steps per appearance.
- On Wayland the [earlier request](composition/before/wayland/tree.json) stayed at 56 pt after the field scrolled. The editor now notifies the input method when the painted anchor changes. The [new trace](composition/wayland/light/1/tree.json) reads the committed rectangle from text-input-v3. Its left edge moves from 56 to 46 pt and back to 56 pt. The driver also checks for repeated commits at rest. A [fixture input method](../../../../ports/linux/examples/fixture_ime.rs) runs on an isolated Sway seat. There are 11 steps in each of four configurations.

The 74 observations cover platform text input and anchor placement. The probes supply their own marked text. Actual system candidate windows, continuous drag resizing, Windows and X11 composition still need separate comparisons.

## Orca speech

Orca 48.1 follows nine focus changes on X11 and Wayland at 1× and 2×. Compare the [X11](speech/x11-2/results.json) and [Wayland](speech/wayland-2/results.json) logs with the corresponding [X11](speech/x11-2/water.flac) and [Wayland](speech/wayland-2/water.flac) monitor recordings. The checks match focus and speech requests, including “Water selected radio button”, “Lyon” and “Find places entry Lake”. Decoding the recordings checks active audio duration. The quoted text comes from Orca’s requests.

The [first X11 2× attempt](speech/initial-x11-2/results.json) missed three announcements during an AT-SPI timeout. An isolated retry passed. The four complete runs cover 36 checkpoints. VoiceOver and Narrator remain open.

## Reproduce

Use the [original native comparison](https://github.com/cloakyard/glassloom/actions/runs/49228151809) for the SwiftUI frames above. The [expanded hosted comparison](https://github.com/cloakyard/glassloom/actions/runs/49245801621) supplied the Mac and Windows search recordings and the Mac composition trace. To check the saved data, install Pillow, NumPy and ffmpeg and run the following from the repository root.

```sh
python3 scripts/verify-toolbar-search.py
python3 scripts/verify-toolbar-composition.py
python3 scripts/verify-toolbar-speech.py --search --audio
```

For new Linux captures, run the following on a prepared host. The two Orca commands use Docker.

```sh
./scripts/compare-adaptive-toolbar-linux --search
./scripts/compare-adaptive-toolbar-linux --composition
./scripts/compare-linux --search-toolbar --orca x11
./scripts/compare-linux --search-toolbar --orca wayland
```

## Initial focus on Windows

In the [first scoped replay](https://github.com/cloakyard/glassloom/actions/runs/49225983248), the field [painted a ring](before/light/highlight.png) but the initial focus notification was missed. [Return sent the typed prefix](before/light/app.log). Clicking the field later enabled suggestions, which hid the problem in pointer-only testing. The editor now checks the focus handle during presentation. The [same key sequence](windows/light/search/app.log) tests the first edit before any click.

## Shared material

The [sampler](../../../../crates/glassloom/examples/search_toolbar.rs) has one strength value and one opaque flag. The toolbar passes them to the field and the command group. Narrowing the real X11 window to 300 pt moves the group into More. Choosing Next inline changes Sunrise to Tidal pool. Choosing Next through More then changes Tidal pool to Orchard.

Compare [Clear](material/1/clear.png), [Frosted](material/1/frosted.png) and [Opaque](material/1/opaque.png) on the same Sunrise backdrop. The checker requires the exposed stripes to stay fixed. The table reports the mean absolute difference per RGB channel between the two strength endpoints, out of 255. This measures the response to the shared setting. It does not measure distance from a SwiftUI target.

| X11 scale | Field | Arrows | Narrow field | More |
| --- | ---: | ---: | ---: | ---: |
| 1× | 18.5 | 35.6 | 34.8 | 14.3 |
| 1.25× | 18.5 | 35.7 | 34.7 | 14.2 |
| 1.5× | 18.4 | 35.4 | 34.7 | 13.6 |
| 2× | 18.5 | 35.6 | 34.6 | 14.2 |

Use `python3 scripts/verify-toolbar-material.py` to check these recordings. To capture a fresh set on a prepared Linux host, run the following from the repository root.

```sh
cargo build --locked --manifest-path ports/linux/Cargo.toml --example search_toolbar
run=$(mktemp -d)
scripts/run-x11-study ports/linux/target/debug/examples/search_toolbar ports/linux/toolbar_material.py 'Glass sampler' "$run"
python3 scripts/verify-toolbar-material.py "$run"
```
